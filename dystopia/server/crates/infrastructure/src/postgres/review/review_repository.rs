use std::collections::HashMap;

use application::review::ports::{
    Change, Decision, RatingSummary, ReviewCounts, ReviewKey, ReviewRepository, ReviewScope,
    UpdateError, Updated,
};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use domain::identity::values::AccountId;
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::{Review, ReviewEvent};
use domain::review::values::{EventId, EventMedia, Rating, ReviewId, Stage};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::cursor::{activity_cursor, activity_position, occurred_cursor, occurred_position};
use super::sql::{activity_page, review_columns};

#[derive(sqlx::FromRow)]
struct ReviewRow {
    id: Uuid,
    author_account_id: Uuid,
    author_profile_id: Uuid,
    target_profile_id: Uuid,
    rating: Option<i16>,
    last_occurred_on: NaiveDate,
    last_activity_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct EventRow {
    id: Uuid,
    review_id: Uuid,
    stage: String,
    outcome: String,
    tags: Vec<String>,
    note: Option<String>,
    occurred_on: NaiveDate,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct MediaRow {
    event_id: Uuid,
    media_id: Uuid,
    media_type: String,
}

const FIND: &str = concat!(
    "SELECT ",
    review_columns!(),
    " FROM review.reviews WHERE id = $1"
);

const LOCK: &str = concat!(
    "SELECT ",
    review_columns!(),
    " FROM review.reviews WHERE id = $1 FOR UPDATE"
);

const LOCK_BY_EVENT: &str = concat!(
    "SELECT ",
    review_columns!(),
    " FROM review.reviews WHERE id = (SELECT review_id FROM review.events WHERE id = $1) FOR UPDATE"
);

const LIST_BY_TARGET: &str = activity_page!("target_profile_id");

const LIST_BY_AUTHOR_PROFILE: &str = activity_page!("author_profile_id");

const LIST_BY_AUTHOR_ACCOUNT: &str = activity_page!("author_account_id");

const LIST_RECENT: &str = concat!(
    "SELECT ",
    review_columns!(),
    " FROM review.reviews WHERE $1::date IS NULL \
     OR (last_occurred_on, created_at, id) < ($1, $2::timestamptz, $3::uuid) \
     ORDER BY last_occurred_on DESC, created_at DESC, id DESC LIMIT $4"
);

const EVENTS: &str = "SELECT id, review_id, stage, outcome, tags, note, occurred_on, created_at, \
     updated_at FROM review.events WHERE review_id = ANY($1) ORDER BY occurred_on, created_at, id";

const MEDIA: &str = "SELECT event_id, media_id, media_type FROM review.event_media \
     WHERE event_id = ANY($1) ORDER BY position, id";

// Ruby's summary averages each author profile first, so one prolific profile does not dominate.
const RATING_SUMMARY: &str = "SELECT COALESCE(avg(profile_average), 0)::float8, count(*)::int4, \
     COALESCE(sum(review_count), 0)::int4 FROM (SELECT avg(rating) AS profile_average, \
     count(id) AS review_count FROM review.reviews WHERE target_profile_id = $1 \
     AND rating IS NOT NULL GROUP BY author_profile_id) AS per_profile";

const COUNTS_BY_ACCOUNT: &str = "SELECT count(*)::int4, \
     (count(*) FILTER (WHERE rating IS NULL))::int4 FROM review.reviews WHERE author_account_id = $1";

const INSERT_REVIEW: &str = concat!(
    "INSERT INTO review.reviews (",
    review_columns!(),
    ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
);

const UPDATE_REVIEW: &str = "UPDATE review.reviews SET rating = $2, last_occurred_on = $3, \
     last_activity_at = $4, updated_at = $5 WHERE id = $1";

const DELETE_REVIEW: &str = "DELETE FROM review.reviews WHERE id = $1";

const INSERT_EVENT: &str = "INSERT INTO review.events (id, review_id, stage, outcome, tags, note, \
     occurred_on, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

const UPDATE_EVENT: &str = "UPDATE review.events SET stage = $2, outcome = $3, tags = $4, \
     note = $5, occurred_on = $6, updated_at = $7 WHERE id = $1";

const DELETE_EVENT: &str = "DELETE FROM review.events WHERE id = $1";

const DELETE_EVENT_MEDIA: &str = "DELETE FROM review.event_media WHERE event_id = $1";

const INSERT_EVENT_MEDIA: &str = "INSERT INTO review.event_media \
     (id, event_id, media_id, media_type, position) VALUES ($1, $2, $3, $4, $5)";

fn event_from(row: EventRow, media: Vec<EventMedia>) -> Result<ReviewEvent, PortError> {
    let stage = Stage::parse(&row.stage).ok_or_else(|| {
        PortError::new(format!("review event {} has stage {}", row.id, row.stage))
    })?;
    Ok(ReviewEvent {
        id: EventId::new(row.id),
        stage,
        outcome: row.outcome,
        tags: row.tags,
        note: row.note,
        occurred_on: row.occurred_on,
        media,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn review_from(row: ReviewRow, events: Vec<ReviewEvent>) -> Result<Review, PortError> {
    let rating = row
        .rating
        .map(|value| Rating::new(i32::from(value)))
        .transpose()
        .map_err(|_| PortError::new(format!("review {} has rating {:?}", row.id, row.rating)))?;
    Ok(Review {
        id: ReviewId::new(row.id),
        author_account: AccountId::new(row.author_account_id),
        author_profile: ProfileId::new(row.author_profile_id),
        target_profile: ProfileId::new(row.target_profile_id),
        rating,
        last_occurred_on: row.last_occurred_on,
        last_activity_at: row.last_activity_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        events,
    })
}

async fn assemble(
    connection: &mut PgConnection,
    rows: Vec<ReviewRow>,
) -> Result<Vec<Review>, PortError> {
    let review_ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let event_rows: Vec<EventRow> = sqlx::query_as(EVENTS)
        .bind(&review_ids)
        .fetch_all(&mut *connection)
        .await
        .map_err(PortError::new)?;
    let event_ids: Vec<Uuid> = event_rows.iter().map(|row| row.id).collect();
    let media_rows: Vec<MediaRow> = sqlx::query_as(MEDIA)
        .bind(&event_ids)
        .fetch_all(&mut *connection)
        .await
        .map_err(PortError::new)?;

    let mut media: HashMap<Uuid, Vec<EventMedia>> = HashMap::new();
    for row in media_rows {
        media.entry(row.event_id).or_default().push(EventMedia {
            id: MediaId::new(row.media_id),
            kind: MediaKind::from_name(&row.media_type),
        });
    }
    let mut events: HashMap<Uuid, Vec<ReviewEvent>> = HashMap::new();
    for row in event_rows {
        let attached = media.remove(&row.id).unwrap_or_default();
        events
            .entry(row.review_id)
            .or_default()
            .push(event_from(row, attached)?);
    }
    rows.into_iter()
        .map(|row| {
            let children = events.remove(&row.id).unwrap_or_default();
            review_from(row, children)
        })
        .collect()
}

async fn read(connection: &mut PgConnection, id: ReviewId) -> Result<Option<Review>, PortError> {
    let row: Option<ReviewRow> = sqlx::query_as(FIND)
        .bind(id.as_uuid())
        .fetch_optional(&mut *connection)
        .await
        .map_err(PortError::new)?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(assemble(connection, vec![row]).await?.pop())
}

// The database keeps microseconds, so a write answers with the rows as stored rather than the aggregate passed in.
async fn read_written(connection: &mut PgConnection, id: ReviewId) -> Result<Review, PortError> {
    read(connection, id)
        .await?
        .ok_or_else(|| PortError::new(format!("review {id} is missing after its write")))
}

async fn lock(connection: &mut PgConnection, key: ReviewKey) -> Result<Option<Review>, PortError> {
    let (sql, id) = match key {
        ReviewKey::Review(id) => (LOCK, id.as_uuid()),
        ReviewKey::Event(id) => (LOCK_BY_EVENT, id.as_uuid()),
    };
    let row: Option<ReviewRow> = sqlx::query_as(sql)
        .bind(id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(PortError::new)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let review = assemble(connection, vec![row]).await?.pop();
    // The event can be removed between finding its parent and taking the lock.
    Ok(review.filter(|review| match key {
        ReviewKey::Review(_) => true,
        ReviewKey::Event(id) => review.events.iter().any(|event| event.id == id),
    }))
}

async fn insert_media(connection: &mut PgConnection, event: &ReviewEvent) -> sqlx::Result<()> {
    for (item, position) in event.media.iter().zip(0_i32..) {
        sqlx::query(INSERT_EVENT_MEDIA)
            .bind(Uuid::now_v7())
            .bind(event.id.as_uuid())
            .bind(item.id.as_uuid())
            .bind(item.kind.name())
            .bind(position)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

async fn insert_event(
    connection: &mut PgConnection,
    review: ReviewId,
    event: &ReviewEvent,
) -> sqlx::Result<()> {
    sqlx::query(INSERT_EVENT)
        .bind(event.id.as_uuid())
        .bind(review.as_uuid())
        .bind(event.stage.as_str())
        .bind(&event.outcome)
        .bind(&event.tags)
        .bind(&event.note)
        .bind(event.occurred_on)
        .bind(event.created_at)
        .bind(event.updated_at)
        .execute(&mut *connection)
        .await?;
    insert_media(connection, event).await
}

async fn insert_review(connection: &mut PgConnection, review: &Review) -> sqlx::Result<()> {
    sqlx::query(INSERT_REVIEW)
        .bind(review.id.as_uuid())
        .bind(review.author_account.as_uuid())
        .bind(review.author_profile.as_uuid())
        .bind(review.target_profile.as_uuid())
        .bind(review.rating.map(|rating| rating.value()))
        .bind(review.last_occurred_on)
        .bind(review.last_activity_at)
        .bind(review.created_at)
        .bind(review.updated_at)
        .execute(&mut *connection)
        .await?;
    for event in &review.events {
        insert_event(connection, review.id, event).await?;
    }
    Ok(())
}

fn activity_query(scope: ReviewScope) -> Option<(&'static str, Uuid)> {
    match scope {
        ReviewScope::Target(id) => Some((LIST_BY_TARGET, id.as_uuid())),
        ReviewScope::AuthorProfile(id) => Some((LIST_BY_AUTHOR_PROFILE, id.as_uuid())),
        ReviewScope::AuthorAccount(id) => Some((LIST_BY_AUTHOR_ACCOUNT, id.as_uuid())),
        ReviewScope::Recent => None,
    }
}

fn review_row_changed(before: &Review, after: &Review) -> bool {
    before.rating != after.rating
        || before.last_occurred_on != after.last_occurred_on
        || before.last_activity_at != after.last_activity_at
        || before.updated_at != after.updated_at
}

fn event_row_changed(before: &ReviewEvent, after: &ReviewEvent) -> bool {
    before.stage != after.stage
        || before.outcome != after.outcome
        || before.tags != after.tags
        || before.note != after.note
        || before.occurred_on != after.occurred_on
        || before.updated_at != after.updated_at
}

// Replacing the aggregate would rewrite all events and their media when only the rating changes.
async fn save_changes(
    connection: &mut PgConnection,
    before: &Review,
    after: &Review,
) -> sqlx::Result<()> {
    if review_row_changed(before, after) {
        sqlx::query(UPDATE_REVIEW)
            .bind(after.id.as_uuid())
            .bind(after.rating.map(|rating| rating.value()))
            .bind(after.last_occurred_on)
            .bind(after.last_activity_at)
            .bind(after.updated_at)
            .execute(&mut *connection)
            .await?;
    }
    for removed in before
        .events
        .iter()
        .filter(|old| after.events.iter().all(|event| event.id != old.id))
    {
        sqlx::query(DELETE_EVENT)
            .bind(removed.id.as_uuid())
            .execute(&mut *connection)
            .await?;
    }
    for event in &after.events {
        let Some(old) = before.events.iter().find(|old| old.id == event.id) else {
            insert_event(connection, after.id, event).await?;
            continue;
        };
        if event_row_changed(old, event) {
            sqlx::query(UPDATE_EVENT)
                .bind(event.id.as_uuid())
                .bind(event.stage.as_str())
                .bind(&event.outcome)
                .bind(&event.tags)
                .bind(&event.note)
                .bind(event.occurred_on)
                .bind(event.updated_at)
                .execute(&mut *connection)
                .await?;
        }
        if old.media != event.media {
            sqlx::query(DELETE_EVENT_MEDIA)
                .bind(event.id.as_uuid())
                .execute(&mut *connection)
                .await?;
            insert_media(connection, event).await?;
        }
    }
    Ok(())
}

pub struct PgReviewRepository {
    pool: PgPool,
}

impl PgReviewRepository {
    pub fn new(pool: PgPool) -> PgReviewRepository {
        PgReviewRepository { pool }
    }
}

#[async_trait]
impl ReviewRepository for PgReviewRepository {
    async fn create(&self, review: &Review) -> Result<Review, PortError> {
        let mut transaction = self.pool.begin().await.map_err(PortError::new)?;
        insert_review(&mut transaction, review)
            .await
            .map_err(PortError::new)?;
        let stored = read_written(&mut transaction, review.id).await?;
        transaction.commit().await.map_err(PortError::new)?;
        Ok(stored)
    }

    async fn find(&self, id: ReviewId) -> Result<Option<Review>, PortError> {
        let mut connection = self.pool.acquire().await.map_err(PortError::new)?;
        read(&mut connection, id).await
    }

    async fn update(&self, key: ReviewKey, change: Change<'_>) -> Result<Updated, UpdateError> {
        let port = |error: sqlx::Error| UpdateError::Port(PortError::new(error));
        let mut transaction = self.pool.begin().await.map_err(port)?;
        let Some(before) = lock(&mut transaction, key)
            .await
            .map_err(UpdateError::Port)?
        else {
            transaction.rollback().await.map_err(port)?;
            return Err(UpdateError::NotFound);
        };
        let mut after = before.clone();
        let decision = match change(&mut after) {
            Ok(decision) => decision,
            Err(rejection) => {
                transaction.rollback().await.map_err(port)?;
                return Err(UpdateError::Rejected(rejection));
            }
        };
        match decision {
            Decision::Keep => {
                transaction.rollback().await.map_err(port)?;
                Ok(Updated::Kept(before))
            }
            Decision::Save => {
                save_changes(&mut transaction, &before, &after)
                    .await
                    .map_err(port)?;
                let stored = read_written(&mut transaction, after.id)
                    .await
                    .map_err(UpdateError::Port)?;
                transaction.commit().await.map_err(port)?;
                Ok(Updated::Saved(stored))
            }
            Decision::Delete => {
                sqlx::query(DELETE_REVIEW)
                    .bind(before.id.as_uuid())
                    .execute(&mut *transaction)
                    .await
                    .map_err(port)?;
                transaction.commit().await.map_err(port)?;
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
        let limit = i64::from(limit);
        let mut connection = self.pool.acquire().await.map_err(PortError::new)?;
        let rows: Vec<ReviewRow> = match activity_query(scope) {
            None => {
                let position = occurred_position(after);
                sqlx::query_as(LIST_RECENT)
                    .bind(position.as_ref().map(|at| at.last_occurred_on))
                    .bind(position.as_ref().map(|at| at.created_at))
                    .bind(position.as_ref().map(|at| at.id))
                    .bind(limit)
                    .fetch_all(&mut *connection)
                    .await
            }
            Some((sql, owner)) => {
                let position = activity_position(after);
                sqlx::query_as(sql)
                    .bind(owner)
                    .bind(position.as_ref().map(|at| at.last_activity_at))
                    .bind(position.as_ref().map(|at| at.id))
                    .bind(limit)
                    .fetch_all(&mut *connection)
                    .await
            }
        }
        .map_err(PortError::new)?;
        let cursor = match scope {
            ReviewScope::Recent => occurred_cursor,
            ReviewScope::Target(_)
            | ReviewScope::AuthorProfile(_)
            | ReviewScope::AuthorAccount(_) => activity_cursor,
        };
        Ok(assemble(&mut connection, rows)
            .await?
            .into_iter()
            .map(|review| Listed {
                cursor: cursor(&review),
                item: review,
            })
            .collect())
    }

    async fn rating_summary(&self, target: ProfileId) -> Result<RatingSummary, PortError> {
        let (average_rating, rater_count, review_count): (f64, i32, i32) =
            sqlx::query_as(RATING_SUMMARY)
                .bind(target.as_uuid())
                .fetch_one(&self.pool)
                .await
                .map_err(PortError::new)?;
        Ok(RatingSummary {
            average_rating,
            rater_count,
            review_count,
        })
    }

    async fn counts_by_account(&self, account: AccountId) -> Result<ReviewCounts, PortError> {
        let (total, unrated): (i32, i32) = sqlx::query_as(COUNTS_BY_ACCOUNT)
            .bind(account.as_uuid())
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(ReviewCounts { total, unrated })
    }
}
