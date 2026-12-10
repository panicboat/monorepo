use std::sync::Mutex;

use application::footprints::ports::Visit;
use application::messaging::ports::{Message, Thread};
use application::notifications::ports::Notification;
use chrono::{DateTime, Utc};
use domain::messaging::values::{MessageId, ThreadId};
use domain::profile::values::ProfileId;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use uuid::Uuid;

const DEFAULT_TEST_DATABASE_URL: &str = "postgres://postgres:password@localhost:5432/monolith_test";

pub fn database_url() -> String {
    std::env::var("TEST_DATABASE_URL").unwrap_or(DEFAULT_TEST_DATABASE_URL.to_string())
}

pub async fn pool() -> PgPool {
    PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url())
        .await
        .expect("the test database is reachable")
}

async fn insert_profile(pool: &PgPool, account_id: Uuid, profile_id: Uuid) -> (Uuid, Uuid) {
    sqlx::query("INSERT INTO identity.accounts (id, role) VALUES ($1, 1)")
        .bind(account_id)
        .execute(pool)
        .await
        .expect("an account is inserted");
    insert_profile_row(pool, account_id, profile_id).await;
    (account_id, profile_id)
}

async fn insert_profile_row(pool: &PgPool, account_id: Uuid, profile_id: Uuid) {
    sqlx::query(
        "INSERT INTO profile.profiles (id, account_id, display_name) VALUES ($1, $2, 'User')",
    )
    .bind(profile_id)
    .bind(account_id)
    .execute(pool)
    .await
    .expect("a profile is inserted");
}

// Removal runs in Drop, not at the end of a test, so a failing test leaves no row for Ruby's count specs.
#[derive(Default)]
pub struct Cleanup {
    media_ids: Mutex<Vec<Uuid>>,
    account_ids: Mutex<Vec<Uuid>>,
    post_ids: Mutex<Vec<Uuid>>,
    review_ids: Mutex<Vec<Uuid>>,
    block_ids: Mutex<Vec<Uuid>>,
    follow_ids: Mutex<Vec<Uuid>>,
    notification_profile_ids: Mutex<Vec<Uuid>>,
    messaging_profile_ids: Mutex<Vec<Uuid>>,
    messaging_thread_ids: Mutex<Vec<Uuid>>,
    footprints_profile_ids: Mutex<Vec<Uuid>>,
}

impl Cleanup {
    pub fn new() -> Cleanup {
        Cleanup::default()
    }

    pub fn track_media(&self, id: Uuid) {
        self.media_ids.lock().unwrap().push(id);
    }

    pub fn track_account(&self, id: Uuid) {
        self.account_ids.lock().unwrap().push(id);
    }

    // Deleting a post cascades to its comments and their media rows.
    pub fn track_post(&self, id: Uuid) {
        self.post_ids.lock().unwrap().push(id);
    }

    // Deleting a review cascades to its events and their media rows.
    pub fn track_review(&self, id: Uuid) {
        self.review_ids.lock().unwrap().push(id);
    }

    pub fn track_notification_profile(&self, id: Uuid) {
        self.notification_profile_ids.lock().unwrap().push(id);
    }

    pub fn track_messaging_profile(&self, id: Uuid) {
        self.messaging_profile_ids.lock().unwrap().push(id);
    }

    pub fn track_footprints_profile(&self, id: Uuid) {
        self.footprints_profile_ids.lock().unwrap().push(id);
    }

    pub async fn insert_thread(&self, pool: &PgPool, thread: &Thread) {
        self.messaging_thread_ids
            .lock()
            .unwrap()
            .push(thread.id.as_uuid());
        sqlx::query(
            "INSERT INTO messaging.threads (id, profile_a, profile_b, last_message_at, created_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(thread.id.as_uuid())
        .bind(thread.profile_a.map(|profile| profile.as_uuid()))
        .bind(thread.profile_b.map(|profile| profile.as_uuid()))
        .bind(thread.last_message_at)
        .bind(thread.created_at)
        .execute(pool)
        .await
        .expect("a thread is inserted");
    }

    pub async fn insert_message(&self, pool: &PgPool, message: &Message) {
        self.messaging_thread_ids
            .lock()
            .unwrap()
            .push(message.thread_id.as_uuid());
        sqlx::query(
            "INSERT INTO messaging.messages (id, thread_id, sender_profile_id, content, created_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(message.id.as_uuid())
        .bind(message.thread_id.as_uuid())
        .bind(message.sender.map(|profile| profile.as_uuid()))
        .bind(&message.content)
        .bind(message.created_at)
        .execute(pool)
        .await
        .expect("a message is inserted");
    }

    pub async fn insert_read_state(
        &self,
        pool: &PgPool,
        thread: ThreadId,
        profile: ProfileId,
        last_read: Option<MessageId>,
        updated_at: DateTime<Utc>,
    ) {
        self.track_messaging_profile(profile.as_uuid());
        self.messaging_thread_ids
            .lock()
            .unwrap()
            .push(thread.as_uuid());
        sqlx::query(
            "INSERT INTO messaging.read_states (thread_id, profile_id, last_read_message_id, updated_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(thread.as_uuid())
        .bind(profile.as_uuid())
        .bind(last_read.map(|message| message.as_uuid()))
        .bind(updated_at)
        .execute(pool)
        .await
        .expect("a read state is inserted");
    }

    pub async fn insert_visit(&self, pool: &PgPool, visit: &Visit) {
        self.track_footprints_profile(visit.visitor.as_uuid());
        self.track_footprints_profile(visit.visited.as_uuid());
        sqlx::query(
            "INSERT INTO footprints.visits \
             (id, visitor_profile_id, visited_profile_id, last_visited_at, visit_count) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(visit.id.as_uuid())
        .bind(visit.visitor.as_uuid())
        .bind(visit.visited.as_uuid())
        .bind(visit.last_visited_at)
        .bind(visit.visit_count)
        .execute(pool)
        .await
        .expect("a visit is inserted");
    }

    pub async fn insert_footprint_read_state(
        &self,
        pool: &PgPool,
        profile: ProfileId,
        last_read_visit_at: DateTime<Utc>,
    ) {
        self.track_footprints_profile(profile.as_uuid());
        sqlx::query(
            "INSERT INTO footprints.read_states (profile_id, last_read_visit_at) VALUES ($1, $2)",
        )
        .bind(profile.as_uuid())
        .bind(last_read_visit_at)
        .execute(pool)
        .await
        .expect("a footprint read state is inserted");
    }

    pub async fn insert_block(&self, pool: &PgPool, blocker_id: Uuid, blocked_id: Uuid) {
        let id = Uuid::now_v7();
        self.block_ids.lock().unwrap().push(id);
        sqlx::query(
            "INSERT INTO social.blocks (id, blocker_profile_id, blocked_profile_id) \
             VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(blocker_id)
        .bind(blocked_id)
        .execute(pool)
        .await
        .expect("a block is inserted");
    }

    pub async fn insert_follow(
        &self,
        pool: &PgPool,
        follower_id: Uuid,
        followee_id: Uuid,
        status: &str,
    ) {
        let id = Uuid::now_v7();
        self.follow_ids.lock().unwrap().push(id);
        sqlx::query(
            "INSERT INTO social.follows (id, follower_profile_id, followee_profile_id, status) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(follower_id)
        .bind(followee_id)
        .bind(status)
        .execute(pool)
        .await
        .expect("a follow is inserted");
    }

    pub async fn insert_notification(&self, pool: &PgPool, notification: &Notification) {
        self.track_notification_profile(notification.recipient.as_uuid());
        self.track_notification_profile(notification.latest_actor.as_uuid());
        sqlx::query(
            "INSERT INTO notifications.notifications \
             (id, recipient_profile_id, type, target_resource_id, actor_count, \
              latest_actor_profile_id, actor_profile_ids, latest_event_at, read_at, target_post_id) \
             VALUES ($1, $2, $3, $4, $5, $6, ARRAY[$6]::uuid[], $7, $8, $9)",
        )
        .bind(notification.id.as_uuid())
        .bind(notification.recipient.as_uuid())
        .bind(notification.kind.as_str())
        .bind(
            Uuid::parse_str(&notification.target_resource_id)
                .expect("the target resource id is a UUID"),
        )
        .bind(notification.actor_count)
        .bind(notification.latest_actor.as_uuid())
        .bind(notification.latest_event_at)
        .bind(notification.read_at)
        .bind(notification.target_post_id.as_deref().map(|id| {
            Uuid::parse_str(id).expect("the target post id is a UUID")
        }))
        .execute(pool)
        .await
        .expect("a notification is inserted");
    }

    pub async fn create_profile(&self, pool: &PgPool) -> (Uuid, Uuid) {
        let account_id = Uuid::now_v7();
        self.track_account(account_id);
        insert_profile(pool, account_id, Uuid::now_v7()).await
    }

    // The account must come from create_profile, which tracks it, so Drop removes the added profile too.
    pub async fn add_profile(&self, pool: &PgPool, account_id: Uuid) -> Uuid {
        let profile_id = Uuid::now_v7();
        insert_profile_row(pool, account_id, profile_id).await;
        profile_id
    }

    // The columns are the ones Ruby's create_media spec helper writes.
    pub async fn create_media(&self, pool: &PgPool, uploader_id: Uuid, media_type: &str) -> Uuid {
        let id = Uuid::now_v7();
        self.track_media(id);
        sqlx::query(
            "INSERT INTO media.files (id, media_type, media_key, uploader_profile_id) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(media_type)
        .bind(format!("media/{uploader_id}/{id}.jpg"))
        .bind(uploader_id)
        .execute(pool)
        .await
        .expect("a media row is inserted");
        id
    }

    // The columns are the ones Ruby's review and event repositories write; the rest come from the column defaults.
    pub async fn insert_review(
        &self,
        pool: &PgPool,
        author: (Uuid, Uuid),
        target_id: Uuid,
        rating: Option<i16>,
        media: &[(Uuid, &str)],
    ) -> (Uuid, Uuid) {
        let (author_account_id, author_profile_id) = author;
        let review_id = Uuid::now_v7();
        let event_id = Uuid::now_v7();
        self.track_review(review_id);
        sqlx::query(
            "INSERT INTO review.reviews \
             (id, author_account_id, author_profile_id, target_profile_id, rating, last_occurred_on) \
             VALUES ($1, $2, $3, $4, $5, DATE '2026-10-01')",
        )
        .bind(review_id)
        .bind(author_account_id)
        .bind(author_profile_id)
        .bind(target_id)
        .bind(rating)
        .execute(pool)
        .await
        .expect("a review is inserted");
        sqlx::query(
            "INSERT INTO review.events (id, review_id, stage, outcome, tags, note, occurred_on) \
             VALUES ($1, $2, 'service', 'satisfied', ARRAY['punctual'], 'Kind', DATE '2026-10-01')",
        )
        .bind(event_id)
        .bind(review_id)
        .execute(pool)
        .await
        .expect("a review event is inserted");
        for (position, (media_id, media_type)) in (0_i32..).zip(media) {
            sqlx::query(
                "INSERT INTO review.event_media (id, event_id, media_id, media_type, position) \
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(Uuid::now_v7())
            .bind(event_id)
            .bind(media_id)
            .bind(media_type)
            .bind(position)
            .execute(pool)
            .await
            .expect("a review event media row is inserted");
        }
        (review_id, event_id)
    }

    pub async fn attach_media_to_post(&self, pool: &PgPool, media_id: Uuid) {
        let post_id = Uuid::now_v7();
        self.track_post(post_id);
        insert_post(pool, post_id).await;
        sqlx::query(
            "INSERT INTO post.post_media (id, post_id, media_type, media_id) \
             VALUES ($1, $2, 'image', $3)",
        )
        .bind(Uuid::now_v7())
        .bind(post_id)
        .bind(media_id)
        .execute(pool)
        .await
        .expect("a post media row is inserted");
    }

    pub async fn attach_media_to_comment(&self, pool: &PgPool, media_id: Uuid) {
        let post_id = Uuid::now_v7();
        let comment_id = Uuid::now_v7();
        self.track_post(post_id);
        insert_post(pool, post_id).await;
        sqlx::query(
            "INSERT INTO post.comments (id, post_id, author_profile_id, content) \
             VALUES ($1, $2, $3, 'comment')",
        )
        .bind(comment_id)
        .bind(post_id)
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .expect("a comment is inserted");
        sqlx::query(
            "INSERT INTO post.comment_media (id, comment_id, media_type, media_id) \
             VALUES ($1, $2, 'image', $3)",
        )
        .bind(Uuid::now_v7())
        .bind(comment_id)
        .bind(media_id)
        .execute(pool)
        .await
        .expect("a comment media row is inserted");
    }

    pub async fn attach_media_to_review_event(&self, pool: &PgPool, media_id: Uuid) {
        let review_id = Uuid::now_v7();
        let event_id = Uuid::now_v7();
        self.track_review(review_id);
        sqlx::query(
            "INSERT INTO review.reviews \
             (id, author_account_id, author_profile_id, target_profile_id, last_occurred_on) \
             VALUES ($1, $2, $3, $4, CURRENT_DATE)",
        )
        .bind(review_id)
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .expect("a review is inserted");
        sqlx::query(
            "INSERT INTO review.events (id, review_id, stage, outcome, occurred_on) \
             VALUES ($1, $2, 'service', 'satisfied', CURRENT_DATE)",
        )
        .bind(event_id)
        .bind(review_id)
        .execute(pool)
        .await
        .expect("a review event is inserted");
        sqlx::query(
            "INSERT INTO review.event_media (id, event_id, media_id, media_type) \
             VALUES ($1, $2, $3, 'image')",
        )
        .bind(Uuid::now_v7())
        .bind(event_id)
        .bind(media_id)
        .execute(pool)
        .await
        .expect("a review event media row is inserted");
    }
}

async fn insert_post(pool: &PgPool, post_id: Uuid) {
    sqlx::query("INSERT INTO post.posts (id, content, author_profile_id) VALUES ($1, 'post', $2)")
        .bind(post_id)
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .expect("a post is inserted");
}

pub async fn use_profile_media(
    pool: &PgPool,
    profile_id: Uuid,
    avatar_media_id: Option<Uuid>,
    cover_media_id: Option<Uuid>,
) {
    sqlx::query(
        "UPDATE profile.profiles SET avatar_media_id = $2, cover_media_id = $3 WHERE id = $1",
    )
    .bind(profile_id)
    .bind(avatar_media_id)
    .bind(cover_media_id)
    .execute(pool)
    .await
    .expect("profile media is set");
}

pub async fn set_account_role(pool: &PgPool, account_id: Uuid, role: i32) {
    sqlx::query("UPDATE identity.accounts SET role = $2 WHERE id = $1")
        .bind(account_id)
        .bind(role)
        .execute(pool)
        .await
        .expect("an account role is set");
}

pub async fn set_username(pool: &PgPool, profile_id: Uuid, username: &str) {
    sqlx::query("UPDATE profile.profiles SET username = $2 WHERE id = $1")
        .bind(profile_id)
        .bind(username)
        .execute(pool)
        .await
        .expect("a username is set");
}

pub async fn make_profile_private(pool: &PgPool, profile_id: Uuid) {
    sqlx::query("UPDATE profile.profiles SET is_private = true WHERE id = $1")
        .bind(profile_id)
        .execute(pool)
        .await
        .expect("a profile is made private");
}

pub async fn insert_cast(pool: &PgPool, profile_id: Uuid, industry: &str) {
    sqlx::query("INSERT INTO profile.casts (profile_id, industry) VALUES ($1, $2)")
        .bind(profile_id)
        .bind(industry)
        .execute(pool)
        .await
        .expect("a cast is inserted");
}

pub async fn disable_profile(pool: &PgPool, profile_id: Uuid) {
    sqlx::query("UPDATE profile.profiles SET disabled_at = now() WHERE id = $1")
        .bind(profile_id)
        .execute(pool)
        .await
        .expect("a profile is disabled");
}

pub async fn deactivate_account(pool: &PgPool, account_id: Uuid) {
    sqlx::query("UPDATE identity.accounts SET deactivated_at = now() WHERE id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .expect("an account is deactivated");
}

struct TrackedRows {
    media_ids: Vec<Uuid>,
    account_ids: Vec<Uuid>,
    post_ids: Vec<Uuid>,
    review_ids: Vec<Uuid>,
    block_ids: Vec<Uuid>,
    follow_ids: Vec<Uuid>,
    notification_profile_ids: Vec<Uuid>,
    messaging_profile_ids: Vec<Uuid>,
    messaging_thread_ids: Vec<Uuid>,
    footprints_profile_ids: Vec<Uuid>,
}

async fn remove_rows(rows: TrackedRows) -> sqlx::Result<()> {
    let TrackedRows {
        media_ids,
        account_ids,
        post_ids,
        review_ids,
        block_ids,
        follow_ids,
        notification_profile_ids,
        messaging_profile_ids,
        messaging_thread_ids,
        footprints_profile_ids,
    } = rows;
    let mut connection = PgConnection::connect(&database_url()).await?;
    sqlx::query("DELETE FROM post.posts WHERE id = ANY($1)")
        .bind(&post_ids)
        .execute(&mut connection)
        .await?;
    // Reviews written through a spawned server are not tracked by id, so they are found by their author or target.
    sqlx::query(
        "DELETE FROM review.reviews WHERE id = ANY($1) OR author_account_id = ANY($2) \
         OR target_profile_id IN (SELECT id FROM profile.profiles WHERE account_id = ANY($2))",
    )
    .bind(&review_ids)
    .bind(&account_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query("DELETE FROM social.blocks WHERE id = ANY($1)")
        .bind(&block_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query("DELETE FROM social.follows WHERE id = ANY($1)")
        .bind(&follow_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query(
        "DELETE FROM notifications.notifications \
         WHERE recipient_profile_id = ANY($1) OR latest_actor_profile_id = ANY($1)",
    )
    .bind(&notification_profile_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query("DELETE FROM notifications.preferences WHERE profile_id = ANY($1)")
        .bind(&notification_profile_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query("DELETE FROM notifications.push_subscriptions WHERE profile_id = ANY($1)")
        .bind(&notification_profile_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query(
        "DELETE FROM messaging.messages WHERE thread_id = ANY($2) OR thread_id IN \
         (SELECT id FROM messaging.threads WHERE profile_a = ANY($1) OR profile_b = ANY($1))",
    )
    .bind(&messaging_profile_ids)
    .bind(&messaging_thread_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query(
        "DELETE FROM messaging.read_states WHERE profile_id = ANY($1) OR thread_id = ANY($2) OR \
         thread_id IN (SELECT id FROM messaging.threads WHERE profile_a = ANY($1) OR profile_b = ANY($1))",
    )
    .bind(&messaging_profile_ids)
    .bind(&messaging_thread_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query(
        "DELETE FROM messaging.threads WHERE profile_a = ANY($1) OR profile_b = ANY($1) OR id = ANY($2)",
    )
    .bind(&messaging_profile_ids)
    .bind(&messaging_thread_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query(
        "DELETE FROM footprints.visits \
         WHERE visitor_profile_id = ANY($1) OR visited_profile_id = ANY($1)",
    )
    .bind(&footprints_profile_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query("DELETE FROM footprints.read_states WHERE profile_id = ANY($1)")
        .bind(&footprints_profile_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query(
        "DELETE FROM media.files WHERE id = ANY($1) OR owner_account_id = ANY($2) \
         OR uploader_profile_id IN (SELECT id FROM profile.profiles WHERE account_id = ANY($2))",
    )
    .bind(&media_ids)
    .bind(&account_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query(
        "DELETE FROM profile.casts \
         WHERE profile_id IN (SELECT id FROM profile.profiles WHERE account_id = ANY($1))",
    )
    .bind(&account_ids)
    .execute(&mut connection)
    .await?;
    sqlx::query("DELETE FROM profile.profiles WHERE account_id = ANY($1)")
        .bind(&account_ids)
        .execute(&mut connection)
        .await?;
    sqlx::query("DELETE FROM identity.accounts WHERE id = ANY($1)")
        .bind(&account_ids)
        .execute(&mut connection)
        .await?;
    Ok(())
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let rows = TrackedRows {
            media_ids: std::mem::take(&mut *self.media_ids.lock().unwrap()),
            account_ids: std::mem::take(&mut *self.account_ids.lock().unwrap()),
            post_ids: std::mem::take(&mut *self.post_ids.lock().unwrap()),
            review_ids: std::mem::take(&mut *self.review_ids.lock().unwrap()),
            block_ids: std::mem::take(&mut *self.block_ids.lock().unwrap()),
            follow_ids: std::mem::take(&mut *self.follow_ids.lock().unwrap()),
            notification_profile_ids: std::mem::take(
                &mut *self.notification_profile_ids.lock().unwrap(),
            ),
            messaging_profile_ids: std::mem::take(&mut *self.messaging_profile_ids.lock().unwrap()),
            messaging_thread_ids: std::mem::take(&mut *self.messaging_thread_ids.lock().unwrap()),
            footprints_profile_ids: std::mem::take(
                &mut *self.footprints_profile_ids.lock().unwrap(),
            ),
        };
        // A pool belongs to the test's runtime, so a thread with its own runtime and connection removes the rows.
        let outcome = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime is built")
                .block_on(remove_rows(rows))
        })
        .join();
        match outcome {
            Ok(Ok(())) => {}
            // SILENT: a panic in Drop while unwinding aborts the process, so a failed cleanup is only logged.
            Ok(Err(error)) => {
                eprintln!("[testing::shared::postgres::Cleanup] Failed to remove rows: {error}")
            }
            Err(_) => eprintln!("[testing::shared::postgres::Cleanup] The cleanup thread panicked"),
        }
    }
}
