use application::notifications::ports::{Notification, NotificationRepository};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::notifications::values::{NotificationId, NotificationType};
use domain::profile::values::ProfileId;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::postgres::shared::cursor::{decode, encode, text, time, timestamp};

#[derive(sqlx::FromRow)]
struct NotificationRow {
    id: Uuid,
    recipient_profile_id: Uuid,
    kind: String,
    target_resource_id: String,
    actor_count: i32,
    latest_actor_profile_id: Uuid,
    latest_event_at: DateTime<Utc>,
    read_at: Option<DateTime<Utc>>,
    target_post_id: Option<String>,
}

struct Position {
    latest_event_at: DateTime<Utc>,
    id: Uuid,
}

#[derive(Serialize)]
struct CursorKeys {
    created_at: String,
    id: String,
}

// A NULL position reads the first page, so the list keeps one static statement.
const LIST: &str = "SELECT id, recipient_profile_id, type AS kind, \
     target_resource_id::text AS target_resource_id, actor_count, latest_actor_profile_id, \
     latest_event_at, read_at, target_post_id::text AS target_post_id \
     FROM notifications.notifications WHERE recipient_profile_id = $1 \
     AND ($2::timestamptz IS NULL OR (latest_event_at, id) < ($2, $3::uuid)) \
     ORDER BY latest_event_at DESC, id DESC LIMIT $4";

const UNREAD_ACTOR_IDS: &str = "SELECT DISTINCT latest_actor_profile_id \
     FROM notifications.notifications WHERE recipient_profile_id = $1 AND read_at IS NULL";

const COUNT_UNREAD: &str = "SELECT count(*)::int4 FROM notifications.notifications \
     WHERE recipient_profile_id = $1 AND read_at IS NULL AND latest_actor_profile_id = ANY($2)";

const MARK_READ: &str = "UPDATE notifications.notifications SET read_at = $3 \
     WHERE id = $1 AND recipient_profile_id = $2";

const MARK_ALL_READ: &str = "UPDATE notifications.notifications SET read_at = $2 \
     WHERE recipient_profile_id = $1 AND read_at IS NULL";

fn notification_from(row: NotificationRow) -> Result<Notification, PortError> {
    let kind = NotificationType::parse(&row.kind)
        .ok_or_else(|| PortError::new(format!("notification {} has type {}", row.id, row.kind)))?;
    Ok(Notification {
        id: NotificationId::new(row.id),
        recipient: ProfileId::new(row.recipient_profile_id),
        kind,
        target_resource_id: row.target_resource_id,
        actor_count: row.actor_count,
        latest_actor: ProfileId::new(row.latest_actor_profile_id),
        latest_event_at: row.latest_event_at,
        read_at: row.read_at,
        target_post_id: row.target_post_id,
    })
}

fn cursor_of(notification: &Notification) -> Cursor {
    encode(&CursorKeys {
        created_at: timestamp(notification.latest_event_at),
        id: notification.id.to_string(),
    })
}

// Lists compare the id against a uuid column, so an id that is not a UUID would be a database error.
fn id(value: &str) -> Option<Uuid> {
    NotificationId::parse(value).map(|id| id.as_uuid())
}

// FALLBACK: A broken cursor reads as the first page, as Ruby's does.
fn position(cursor: Option<&Cursor>) -> Option<Position> {
    let keys = decode(cursor?)?;
    Some(Position {
        latest_event_at: time(text(&keys, "created_at")?)?,
        id: id(text(&keys, "id")?)?,
    })
}

pub struct PgNotificationRepository {
    pool: PgPool,
}

impl PgNotificationRepository {
    pub fn new(pool: PgPool) -> PgNotificationRepository {
        PgNotificationRepository { pool }
    }
}

#[async_trait]
impl NotificationRepository for PgNotificationRepository {
    async fn list(
        &self,
        recipient: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Notification>>, PortError> {
        let position = position(after);
        let rows: Vec<NotificationRow> = sqlx::query_as(LIST)
            .bind(recipient.as_uuid())
            .bind(position.as_ref().map(|at| at.latest_event_at))
            .bind(position.as_ref().map(|at| at.id))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        rows.into_iter()
            .map(|row| {
                let notification = notification_from(row)?;
                Ok(Listed {
                    cursor: cursor_of(&notification),
                    item: notification,
                })
            })
            .collect()
    }

    async fn unread_actor_ids(&self, recipient: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        let actors: Vec<Uuid> = sqlx::query_scalar(UNREAD_ACTOR_IDS)
            .bind(recipient.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(actors.into_iter().map(ProfileId::new).collect())
    }

    async fn count_unread(
        &self,
        recipient: ProfileId,
        actors: &[ProfileId],
    ) -> Result<i32, PortError> {
        if actors.is_empty() {
            return Ok(0);
        }
        let actors: Vec<Uuid> = actors.iter().map(ProfileId::as_uuid).collect();
        sqlx::query_scalar(COUNT_UNREAD)
            .bind(recipient.as_uuid())
            .bind(actors)
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)
    }

    async fn mark_read(
        &self,
        id: NotificationId,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<bool, PortError> {
        let updated = sqlx::query(MARK_READ)
            .bind(id.as_uuid())
            .bind(recipient.as_uuid())
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?
            .rows_affected();
        Ok(updated > 0)
    }

    async fn mark_all_read(
        &self,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<i32, PortError> {
        let updated = sqlx::query(MARK_ALL_READ)
            .bind(recipient.as_uuid())
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?
            .rows_affected();
        i32::try_from(updated).map_err(PortError::new)
    }
}
