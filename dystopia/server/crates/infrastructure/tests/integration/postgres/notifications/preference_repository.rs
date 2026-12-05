use application::notifications::ports::PreferenceRepository;
use chrono::{DateTime, Utc};
use domain::notifications::values::Preferences;
use infrastructure::postgres::notifications::PgPreferenceRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{at, profile};

fn muted() -> Preferences {
    Preferences {
        comment: false,
        like: false,
        reply: false,
        follow: false,
        mention: false,
        quote: false,
        message: false,
        footprint_unread_badge: false,
        footprints_record_my_visits: false,
    }
}

async fn timestamps(pool: &PgPool, profile: Uuid) -> (DateTime<Utc>, DateTime<Utc>) {
    sqlx::query_as(
        "SELECT created_at, updated_at FROM notifications.preferences WHERE profile_id = $1",
    )
    .bind(profile)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn find_is_none_without_a_row() {
    let cleanup = Cleanup::new();
    let repository = PgPreferenceRepository::new(pool().await);

    assert_eq!(repository.find(profile(&cleanup)).await.unwrap(), None);
}

#[tokio::test]
async fn upsert_creates_the_row_and_find_reads_every_column() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgPreferenceRepository::new(pool.clone());
    let owner = profile(&cleanup);
    let other = profile(&cleanup);
    let mixed = Preferences {
        comment: true,
        like: false,
        reply: true,
        follow: false,
        mention: true,
        quote: false,
        message: true,
        footprint_unread_badge: false,
        footprints_record_my_visits: true,
    };
    let now = at("2026-12-01T10:00:00.123456Z");

    let stored = repository.upsert(owner, &mixed, now).await.unwrap();

    assert_eq!(stored, mixed);
    assert_eq!(repository.find(owner).await.unwrap(), Some(mixed));
    assert_eq!(repository.find(other).await.unwrap(), None);
    assert_eq!(timestamps(&pool, owner.as_uuid()).await, (now, now));
}

#[tokio::test]
async fn upsert_replaces_every_column_and_keeps_created_at() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgPreferenceRepository::new(pool.clone());
    let owner = profile(&cleanup);
    let created = at("2026-12-01T10:00:00Z");
    let updated = at("2026-12-02T10:00:00.654321Z");
    repository
        .upsert(owner, &Preferences::default(), created)
        .await
        .unwrap();

    let stored = repository.upsert(owner, &muted(), updated).await.unwrap();

    assert_eq!(stored, muted());
    assert_eq!(repository.find(owner).await.unwrap(), Some(muted()));
    assert_eq!(timestamps(&pool, owner.as_uuid()).await, (created, updated));
}
