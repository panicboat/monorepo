use chrono::{DateTime, NaiveDate, Utc};

use crate::identity::values::AccountId;
use crate::media::values::MediaId;
use crate::profile::values::ProfileId;
use crate::review::entities::ReviewEvent;
use crate::review::values::{EventId, EventInput, Rating, ReviewId, ReviewRejection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub id: ReviewId,
    pub author_account: AccountId,
    pub author_profile: ProfileId,
    pub target_profile: ProfileId,
    pub rating: Option<Rating>,
    pub last_occurred_on: NaiveDate,
    pub last_activity_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub events: Vec<ReviewEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReview {
    pub id: ReviewId,
    pub event_id: EventId,
    pub author_account: AccountId,
    pub author_profile: ProfileId,
    pub target_profile: ProfileId,
    pub rating: Option<Rating>,
    pub event: EventInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removal {
    Event { detached: Vec<MediaId> },
    Review { detached: Vec<MediaId> },
}

impl Review {
    pub fn create(new: NewReview, now: DateTime<Utc>) -> Review {
        let event = ReviewEvent::create(new.event_id, new.event, now);
        Review {
            id: new.id,
            author_account: new.author_account,
            author_profile: new.author_profile,
            target_profile: new.target_profile,
            rating: new.rating,
            last_occurred_on: event.occurred_on,
            last_activity_at: now,
            created_at: now,
            updated_at: now,
            events: vec![event],
        }
    }

    pub fn ensure_author(&self, account: AccountId) -> Result<(), ReviewRejection> {
        if self.author_account == account {
            Ok(())
        } else {
            Err(ReviewRejection::NotAuthor)
        }
    }

    pub fn set_rating(&mut self, rating: Option<Rating>, now: DateTime<Utc>) {
        self.rating = rating;
        self.updated_at = now;
    }

    pub fn add_event(&mut self, id: EventId, input: EventInput, now: DateTime<Utc>) {
        self.events.push(ReviewEvent::create(id, input, now));
        self.last_activity_at = now;
        self.updated_at = now;
        self.arrange_events();
    }

    pub fn update_event(
        &mut self,
        id: EventId,
        input: EventInput,
        now: DateTime<Utc>,
    ) -> Vec<MediaId> {
        let Some(event) = self.events.iter_mut().find(|event| event.id == id) else {
            return Vec::new();
        };
        let kept: Vec<MediaId> = input.media.iter().map(|item| item.id).collect();
        let detached = event
            .media
            .iter()
            .map(|item| item.id)
            .filter(|media| !kept.contains(media))
            .collect();
        event.replace(input, now);
        self.updated_at = now;
        self.arrange_events();
        detached
    }

    pub fn remove_event(&mut self, id: EventId, now: DateTime<Utc>) -> Removal {
        let Some(index) = self.events.iter().position(|event| event.id == id) else {
            return Removal::Event {
                detached: Vec::new(),
            };
        };
        if self.events.len() <= 1 {
            return Removal::Review {
                detached: self.media_ids(),
            };
        }
        let removed = self.events.remove(index);
        self.updated_at = now;
        self.arrange_events();
        Removal::Event {
            detached: removed.media.iter().map(|item| item.id).collect(),
        }
    }

    pub fn media_ids(&self) -> Vec<MediaId> {
        self.events
            .iter()
            .flat_map(|event| event.media.iter().map(|item| item.id))
            .collect()
    }

    pub fn attached_media(&self, event: EventId) -> Vec<MediaId> {
        self.events
            .iter()
            .filter(|candidate| candidate.id == event)
            .flat_map(|candidate| candidate.media.iter().map(|item| item.id))
            .collect()
    }

    fn arrange_events(&mut self) {
        self.events
            .sort_by_key(|event| (event.occurred_on, event.created_at, event.id.as_uuid()));
        if let Some(latest) = self.events.iter().map(|event| event.occurred_on).max() {
            self.last_occurred_on = latest;
        }
    }
}
