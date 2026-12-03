use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::review::ports::{
    Change, Decision, RatingSummary, ReviewCounts, ReviewKey, ReviewRepository, ReviewScope,
    UpdateError, Updated,
};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::values::ReviewId;

// The cursor is the review id, so a page resumes after the row it names and an unknown cursor reads from the top.
#[derive(Default)]
pub struct FakeReviewRepository {
    rows: Mutex<HashMap<ReviewId, Review>>,
    pub erroring: AtomicBool,
}

impl FakeReviewRepository {
    pub fn new() -> FakeReviewRepository {
        FakeReviewRepository::default()
    }

    pub fn insert(&self, review: Review) -> Review {
        let stored = as_stored(review);
        self.rows.lock().unwrap().insert(stored.id, stored.clone());
        stored
    }

    pub fn stored(&self, id: ReviewId) -> Option<Review> {
        self.rows.lock().unwrap().get(&id).cloned()
    }

    fn fail_if_erroring(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }

    fn find_by_key(&self, key: ReviewKey) -> Option<Review> {
        let rows = self.rows.lock().unwrap();
        match key {
            ReviewKey::Review(id) => rows.get(&id).cloned(),
            ReviewKey::Event(id) => rows
                .values()
                .find(|review| review.events.iter().any(|event| event.id == id))
                .cloned(),
        }
    }
}

fn micros(time: DateTime<Utc>) -> DateTime<Utc> {
    time.trunc_subsecs(6)
}

// Postgres keeps microseconds, so the fake stores and answers with times cut to microseconds as well.
fn as_stored(mut review: Review) -> Review {
    review.last_activity_at = micros(review.last_activity_at);
    review.created_at = micros(review.created_at);
    review.updated_at = micros(review.updated_at);
    for event in &mut review.events {
        event.created_at = micros(event.created_at);
        event.updated_at = micros(event.updated_at);
    }
    review
}

fn in_scope(review: &Review, scope: ReviewScope) -> bool {
    match scope {
        ReviewScope::Target(profile) => review.target_profile == profile,
        ReviewScope::AuthorProfile(profile) => review.author_profile == profile,
        ReviewScope::AuthorAccount(account) => review.author_account == account,
        ReviewScope::Recent => true,
    }
}

fn arrange(rows: &mut [Review], scope: ReviewScope) {
    match scope {
        ReviewScope::Recent => rows.sort_by(|a, b| {
            (b.last_occurred_on, b.created_at, b.id.as_uuid()).cmp(&(
                a.last_occurred_on,
                a.created_at,
                a.id.as_uuid(),
            ))
        }),
        _ => rows.sort_by(|a, b| {
            (b.last_activity_at, b.id.as_uuid()).cmp(&(a.last_activity_at, a.id.as_uuid()))
        }),
    }
}

#[async_trait]
impl ReviewRepository for FakeReviewRepository {
    async fn create(&self, review: &Review) -> Result<Review, PortError> {
        self.fail_if_erroring()?;
        Ok(self.insert(review.clone()))
    }

    async fn find(&self, id: ReviewId) -> Result<Option<Review>, PortError> {
        self.fail_if_erroring()?;
        Ok(self.stored(id))
    }

    async fn update(&self, key: ReviewKey, change: Change<'_>) -> Result<Updated, UpdateError> {
        self.fail_if_erroring().map_err(UpdateError::Port)?;
        let before = self.find_by_key(key).ok_or(UpdateError::NotFound)?;
        let mut after = before.clone();
        match change(&mut after).map_err(UpdateError::Rejected)? {
            Decision::Save => Ok(Updated::Saved(self.insert(after))),
            Decision::Keep => Ok(Updated::Kept(before)),
            Decision::Delete => {
                self.rows.lock().unwrap().remove(&before.id);
                Ok(Updated::Deleted(before))
            }
        }
    }

    async fn list(
        &self,
        scope: ReviewScope,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Review>>, PortError> {
        self.fail_if_erroring()?;
        let mut rows: Vec<Review> = self
            .rows
            .lock()
            .unwrap()
            .values()
            .filter(|review| in_scope(review, scope))
            .cloned()
            .collect();
        arrange(&mut rows, scope);
        let start = after
            .and_then(|cursor| {
                rows.iter()
                    .position(|review| review.id.to_string() == cursor.as_str())
            })
            .map_or(0, |index| index + 1);
        Ok(rows
            .into_iter()
            .skip(start)
            .take(limit as usize)
            .map(|review| Listed {
                cursor: Cursor::new(review.id.to_string()),
                item: review,
            })
            .collect())
    }

    async fn rating_summary(&self, target: ProfileId) -> Result<RatingSummary, PortError> {
        self.fail_if_erroring()?;
        let mut per_profile: HashMap<ProfileId, Vec<f64>> = HashMap::new();
        for review in self.rows.lock().unwrap().values() {
            if review.target_profile != target {
                continue;
            }
            if let Some(rating) = review.rating {
                per_profile
                    .entry(review.author_profile)
                    .or_default()
                    .push(f64::from(rating.value()));
            }
        }
        let review_count: usize = per_profile.values().map(Vec::len).sum();
        if review_count == 0 {
            return Ok(RatingSummary {
                average_rating: 0.0,
                rater_count: 0,
                review_count: 0,
            });
        }
        let averages: Vec<f64> = per_profile
            .values()
            .map(|ratings| ratings.iter().sum::<f64>() / ratings.len() as f64)
            .collect();
        Ok(RatingSummary {
            average_rating: averages.iter().sum::<f64>() / averages.len() as f64,
            rater_count: averages.len() as i32,
            review_count: review_count as i32,
        })
    }

    async fn counts_by_account(&self, account: AccountId) -> Result<ReviewCounts, PortError> {
        self.fail_if_erroring()?;
        let rows = self.rows.lock().unwrap();
        let authored: Vec<&Review> = rows
            .values()
            .filter(|review| review.author_account == account)
            .collect();
        Ok(ReviewCounts {
            total: authored.len() as i32,
            unrated: authored
                .iter()
                .filter(|review| review.rating.is_none())
                .count() as i32,
        })
    }
}
