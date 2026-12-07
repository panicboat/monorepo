use application::messaging::ports::{Message, MessagingRepository, Thread};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::messaging::values::{MessageContent, MessageId, ThreadId, ThreadPair};
use domain::profile::values::ProfileId;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::postgres::cursor::{decode, encode, text, time, timestamp};

#[derive(sqlx::FromRow)]
struct ThreadRow {
    id: Uuid,
    profile_a: Option<Uuid>,
    profile_b: Option<Uuid>,
    last_message_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct MessageRow {
    id: Uuid,
    thread_id: Uuid,
    sender_profile_id: Option<Uuid>,
    content: String,
    created_at: DateTime<Utc>,
}

struct ThreadPosition {
    last_message_at: Option<DateTime<Utc>>,
    id: Uuid,
}

struct MessagePosition {
    created_at: DateTime<Utc>,
    id: Uuid,
}

#[derive(Serialize)]
struct ThreadCursorKeys {
    last_message_at: Option<String>,
    id: String,
}

#[derive(Serialize)]
struct MessageCursorKeys {
    created_at: String,
    id: String,
}

// A NULL id reads the first page and a NULL time continues among the threads without a message, so the list keeps one static statement.
const LIST_THREADS: &str = "SELECT id, profile_a, profile_b, last_message_at, created_at \
     FROM messaging.threads WHERE (profile_a = $1 OR profile_b = $1) \
     AND ($3::uuid IS NULL \
       OR ($2::timestamptz IS NULL AND last_message_at IS NULL AND id < $3) \
       OR ($2::timestamptz IS NOT NULL AND (last_message_at < $2 \
            OR (last_message_at = $2 AND id < $3) OR last_message_at IS NULL))) \
     ORDER BY last_message_at DESC NULLS LAST, id DESC LIMIT $4";

const LIST_MESSAGES: &str = "SELECT id, thread_id, sender_profile_id, content, created_at \
     FROM messaging.messages WHERE thread_id = $1 \
     AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3::uuid)) \
     ORDER BY created_at DESC, id DESC LIMIT $4";

// The no-op update on conflict makes RETURNING answer with the existing row.
const UPSERT_THREAD: &str = "INSERT INTO messaging.threads \
     (id, profile_a, profile_b, last_message_at, created_at) VALUES ($1, $2, $3, NULL, $4) \
     ON CONFLICT (profile_a, profile_b) DO UPDATE SET profile_a = EXCLUDED.profile_a \
     RETURNING id, profile_a, profile_b, last_message_at, created_at";

const FIND_THREAD: &str = "SELECT id, profile_a, profile_b, last_message_at, created_at \
     FROM messaging.threads WHERE id = $1";

const INSERT_MESSAGE: &str = "INSERT INTO messaging.messages \
     (id, thread_id, sender_profile_id, content, created_at) VALUES ($1, $2, $3, $4, $5) \
     RETURNING id, thread_id, sender_profile_id, content, created_at";

const TOUCH_THREAD: &str = "UPDATE messaging.threads SET last_message_at = $2 WHERE id = $1";

const LAST_MESSAGE: &str = "SELECT id, thread_id, sender_profile_id, content, created_at \
     FROM messaging.messages WHERE thread_id = $1 \
     ORDER BY created_at DESC, id DESC LIMIT 1";

// The last read message is joined by id alone, and an unknown one leaves every message unread.
const UNREAD_COUNT: &str = "SELECT count(*)::int4 FROM messaging.messages m \
     LEFT JOIN messaging.read_states rs ON rs.thread_id = m.thread_id AND rs.profile_id = $2 \
     LEFT JOIN messaging.messages cutoff ON cutoff.id = rs.last_read_message_id \
     WHERE m.thread_id = $1 AND m.sender_profile_id <> $2 \
     AND (cutoff.created_at IS NULL OR m.created_at > cutoff.created_at)";

const MESSAGE_IN_THREAD: &str =
    "SELECT EXISTS (SELECT 1 FROM messaging.messages WHERE thread_id = $1 AND id = $2)";

const UPSERT_READ_STATE: &str = "INSERT INTO messaging.read_states \
     (thread_id, profile_id, last_read_message_id, updated_at) VALUES ($1, $2, $3, $4) \
     ON CONFLICT (thread_id, profile_id) DO UPDATE SET \
     last_read_message_id = EXCLUDED.last_read_message_id, updated_at = EXCLUDED.updated_at";

const COUNTERPART_IDS: &str = "SELECT DISTINCT counterpart FROM (\
     SELECT CASE WHEN profile_a = $1 THEN profile_b ELSE profile_a END AS counterpart \
     FROM messaging.threads WHERE profile_a = $1 OR profile_b = $1) threads \
     WHERE counterpart IS NOT NULL";

const TOTAL_UNREAD_COUNT: &str = "SELECT count(*)::int4 FROM messaging.threads t \
     JOIN messaging.messages m ON m.thread_id = t.id \
     LEFT JOIN messaging.read_states rs ON rs.thread_id = t.id AND rs.profile_id = $1 \
     LEFT JOIN messaging.messages cutoff ON cutoff.id = rs.last_read_message_id \
     WHERE (t.profile_a = $1 OR t.profile_b = $1) \
     AND m.sender_profile_id <> $1 AND m.sender_profile_id = ANY($2) \
     AND (cutoff.created_at IS NULL OR m.created_at > cutoff.created_at)";

impl From<ThreadRow> for Thread {
    fn from(row: ThreadRow) -> Thread {
        Thread {
            id: ThreadId::new(row.id),
            profile_a: row.profile_a.map(ProfileId::new),
            profile_b: row.profile_b.map(ProfileId::new),
            last_message_at: row.last_message_at,
            created_at: row.created_at,
        }
    }
}

impl From<MessageRow> for Message {
    fn from(row: MessageRow) -> Message {
        Message {
            id: MessageId::new(row.id),
            thread_id: ThreadId::new(row.thread_id),
            sender: row.sender_profile_id.map(ProfileId::new),
            content: row.content,
            created_at: row.created_at,
        }
    }
}

fn thread_cursor_of(thread: &Thread) -> Cursor {
    encode(&ThreadCursorKeys {
        last_message_at: thread.last_message_at.map(timestamp),
        id: thread.id.to_string(),
    })
}

fn message_cursor_of(message: &Message) -> Cursor {
    encode(&MessageCursorKeys {
        created_at: timestamp(message.created_at),
        id: message.id.to_string(),
    })
}

// FALLBACK: A broken cursor reads as the first page, as Ruby's does.
fn thread_position(cursor: Option<&Cursor>) -> Option<ThreadPosition> {
    let keys = decode(cursor?)?;
    let id = ThreadId::parse(text(&keys, "id")?)?.as_uuid();
    let last_message_at = match keys.get("last_message_at") {
        None | Some(Value::Null) => None,
        Some(Value::String(at)) => Some(time(at)?),
        Some(_) => return None,
    };
    Some(ThreadPosition {
        last_message_at,
        id,
    })
}

// FALLBACK: A broken cursor reads as the first page, as Ruby's does.
fn message_position(cursor: Option<&Cursor>) -> Option<MessagePosition> {
    let keys = decode(cursor?)?;
    Some(MessagePosition {
        created_at: time(text(&keys, "created_at")?)?,
        id: MessageId::parse(text(&keys, "id")?)?.as_uuid(),
    })
}

pub struct PgMessagingRepository {
    pool: PgPool,
}

impl PgMessagingRepository {
    pub fn new(pool: PgPool) -> PgMessagingRepository {
        PgMessagingRepository { pool }
    }
}

#[async_trait]
impl MessagingRepository for PgMessagingRepository {
    async fn upsert_thread(
        &self,
        pair: ThreadPair,
        now: DateTime<Utc>,
    ) -> Result<Thread, PortError> {
        let row: ThreadRow = sqlx::query_as(UPSERT_THREAD)
            .bind(ThreadId::generate().as_uuid())
            .bind(pair.profile_a().as_uuid())
            .bind(pair.profile_b().as_uuid())
            .bind(now)
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.into())
    }

    async fn find_thread(&self, id: ThreadId) -> Result<Option<Thread>, PortError> {
        let row: Option<ThreadRow> = sqlx::query_as(FIND_THREAD)
            .bind(id.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.map(Thread::from))
    }

    async fn insert_message(
        &self,
        thread: ThreadId,
        sender: ProfileId,
        content: &MessageContent,
        now: DateTime<Utc>,
    ) -> Result<Message, PortError> {
        let mut transaction = self.pool.begin().await.map_err(PortError::new)?;
        let row: MessageRow = sqlx::query_as(INSERT_MESSAGE)
            .bind(MessageId::generate().as_uuid())
            .bind(thread.as_uuid())
            .bind(sender.as_uuid())
            .bind(content.as_str())
            .bind(now)
            .fetch_one(&mut *transaction)
            .await
            .map_err(PortError::new)?;
        sqlx::query(TOUCH_THREAD)
            .bind(thread.as_uuid())
            .bind(now)
            .execute(&mut *transaction)
            .await
            .map_err(PortError::new)?;
        transaction.commit().await.map_err(PortError::new)?;
        Ok(row.into())
    }

    async fn last_message(&self, thread: ThreadId) -> Result<Option<Message>, PortError> {
        let row: Option<MessageRow> = sqlx::query_as(LAST_MESSAGE)
            .bind(thread.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.map(Message::from))
    }

    async fn unread_count(&self, thread: ThreadId, profile: ProfileId) -> Result<i32, PortError> {
        sqlx::query_scalar(UNREAD_COUNT)
            .bind(thread.as_uuid())
            .bind(profile.as_uuid())
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)
    }

    async fn list_threads(
        &self,
        profile: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Thread>>, PortError> {
        let position = thread_position(after);
        let rows: Vec<ThreadRow> = sqlx::query_as(LIST_THREADS)
            .bind(profile.as_uuid())
            .bind(position.as_ref().and_then(|at| at.last_message_at))
            .bind(position.as_ref().map(|at| at.id))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let thread = Thread::from(row);
                Listed {
                    cursor: thread_cursor_of(&thread),
                    item: thread,
                }
            })
            .collect())
    }

    async fn list_messages(
        &self,
        thread: ThreadId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Message>>, PortError> {
        let position = message_position(after);
        let rows: Vec<MessageRow> = sqlx::query_as(LIST_MESSAGES)
            .bind(thread.as_uuid())
            .bind(position.as_ref().map(|at| at.created_at))
            .bind(position.as_ref().map(|at| at.id))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let message = Message::from(row);
                Listed {
                    cursor: message_cursor_of(&message),
                    item: message,
                }
            })
            .collect())
    }

    async fn message_in_thread(
        &self,
        thread: ThreadId,
        message: MessageId,
    ) -> Result<bool, PortError> {
        sqlx::query_scalar(MESSAGE_IN_THREAD)
            .bind(thread.as_uuid())
            .bind(message.as_uuid())
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)
    }

    async fn upsert_read_state(
        &self,
        thread: ThreadId,
        profile: ProfileId,
        last_read: Option<MessageId>,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        sqlx::query(UPSERT_READ_STATE)
            .bind(thread.as_uuid())
            .bind(profile.as_uuid())
            .bind(last_read.map(|message| message.as_uuid()))
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }

    async fn counterpart_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        let counterparts: Vec<Uuid> = sqlx::query_scalar(COUNTERPART_IDS)
            .bind(profile.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(counterparts.into_iter().map(ProfileId::new).collect())
    }

    async fn total_unread_count(
        &self,
        profile: ProfileId,
        senders: &[ProfileId],
    ) -> Result<i32, PortError> {
        if senders.is_empty() {
            return Ok(0);
        }
        let senders: Vec<Uuid> = senders.iter().map(ProfileId::as_uuid).collect();
        sqlx::query_scalar(TOTAL_UNREAD_COUNT)
            .bind(profile.as_uuid())
            .bind(senders)
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)
    }
}
