use std::collections::HashSet;
use std::error::Error;

use application::media::ports::{MediaRepository, NewMedia};
use chrono::Utc;
use domain::identity::values::AccountId;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use infrastructure::postgres::media::PgMediaRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

async fn count(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn key(raw: String) -> MediaKey {
    MediaKey::stored(raw).unwrap()
}

fn new_media(id: MediaId, kind: MediaKind, profile_id: Uuid, account_id: Uuid) -> NewMedia {
    NewMedia {
        id,
        kind,
        filename: "a.png".to_string(),
        content_type: "image/png".to_string(),
        size_bytes: 1,
        key: key(format!("media/{profile_id}/{id}.png")),
        thumbnail_key: None,
        uploader: ProfileId::new(profile_id),
        owner: AccountId::new(account_id),
    }
}

#[tokio::test]
async fn creates_and_reads_back_a_row() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let repository = PgMediaRepository::new(pool.clone());
    let id = MediaId::generate();
    cleanup.track_media(id.as_uuid());
    let new = NewMedia {
        id,
        kind: MediaKind::Video,
        filename: "clip.mp4".to_string(),
        content_type: "video/mp4".to_string(),
        size_bytes: 4096,
        key: key(format!("media/{profile_id}/{id}.mp4")),
        thumbnail_key: Some(key(format!("media/{profile_id}/{id}-thumb.jpg"))),
        uploader: ProfileId::new(profile_id),
        owner: AccountId::new(account_id),
    };

    let created = repository.create(new.clone()).await.unwrap();
    let found = repository.find(id).await.unwrap().unwrap();

    assert_eq!(created.id, id);
    assert_eq!(found.kind, MediaKind::Video);
    assert_eq!(found.filename.as_deref(), Some("clip.mp4"));
    assert_eq!(found.content_type.as_deref(), Some("video/mp4"));
    assert_eq!(found.size_bytes, Some(4096));
    assert_eq!(found.key, Some(new.key));
    assert_eq!(found.thumbnail_key, new.thumbnail_key);
    assert_eq!(found.uploader, Some(ProfileId::new(profile_id)));
    assert_eq!(found.owner, Some(AccountId::new(account_id)));
    assert_eq!(found.created_at, created.created_at);
    assert!(
        Utc::now()
            .signed_duration_since(found.created_at)
            .num_seconds()
            .abs()
            < 60
    );
}

#[tokio::test]
async fn reads_a_row_ruby_wrote_with_nulls() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMediaRepository::new(pool.clone());
    let id = MediaId::generate();
    cleanup.track_media(id.as_uuid());
    sqlx::query("INSERT INTO media.files (id, media_type, media_key) VALUES ($1, 'image', $2)")
        .bind(id.as_uuid())
        .bind(format!("media/image/{id}.png"))
        .execute(&pool)
        .await
        .unwrap();

    let found = repository.find(id).await.unwrap().unwrap();

    assert_eq!(found.kind, MediaKind::Image);
    assert_eq!(found.key, Some(key(format!("media/image/{id}.png"))));
    assert_eq!(found.filename, None);
    assert_eq!(found.content_type, None);
    assert_eq!(found.size_bytes, None);
    assert_eq!(found.thumbnail_key, None);
    assert_eq!(found.uploader, None);
    assert_eq!(found.owner, None);
}

#[tokio::test]
async fn reads_a_row_ruby_wrote_with_nulls_and_an_unknown_kind() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMediaRepository::new(pool.clone());
    let id = MediaId::generate();
    cleanup.track_media(id.as_uuid());
    sqlx::query("INSERT INTO media.files (id, media_type) VALUES ($1, 'gif')")
        .bind(id.as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    let found = repository.find(id).await.unwrap().unwrap();

    assert_eq!(found.id, id);
    assert_eq!(found.kind, MediaKind::Unknown);
    assert_eq!(found.filename, None);
    assert_eq!(found.content_type, None);
    assert_eq!(found.size_bytes, None);
    assert_eq!(found.key, None);
    assert_eq!(found.thumbnail_key, None);
    assert_eq!(found.uploader, None);
    assert_eq!(found.owner, None);
}

#[tokio::test]
async fn reads_an_empty_stored_key_as_absent() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMediaRepository::new(pool.clone());
    let id = MediaId::generate();
    cleanup.track_media(id.as_uuid());
    sqlx::query(
        "INSERT INTO media.files (id, media_type, media_key, thumbnail_key) VALUES ($1, 'image', '', '')",
    )
    .bind(id.as_uuid())
    .execute(&pool)
    .await
    .unwrap();

    let found = repository.find(id).await.unwrap().unwrap();

    assert_eq!(found.key, None);
    assert_eq!(found.thumbnail_key, None);
}

#[tokio::test]
async fn deletes_a_row() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let repository = PgMediaRepository::new(pool.clone());
    let id = MediaId::generate();
    cleanup.track_media(id.as_uuid());
    repository
        .create(new_media(id, MediaKind::Image, profile_id, account_id))
        .await
        .unwrap();

    repository.delete(id).await.unwrap();

    assert!(repository.find(id).await.unwrap().is_none());
    repository.delete(id).await.unwrap();
}

#[tokio::test]
async fn finds_many_rows_and_skips_missing_ids() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let repository = PgMediaRepository::new(pool.clone());
    let first = MediaId::generate();
    let second = MediaId::generate();
    let missing = MediaId::generate();
    for id in [first, second] {
        cleanup.track_media(id.as_uuid());
        repository
            .create(new_media(id, MediaKind::Image, profile_id, account_id))
            .await
            .unwrap();
    }

    let found = repository
        .find_many(&[first, missing, second, first])
        .await
        .unwrap();

    let ids: HashSet<MediaId> = found.iter().map(|media| media.id).collect();
    assert_eq!(found.len(), 2);
    assert_eq!(ids, HashSet::from([first, second]));
    assert!(repository.find_many(&[]).await.unwrap().is_empty());
}

#[tokio::test]
async fn owned_ids_filters_by_uploader() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let other_profile_id = cleanup.add_profile(&pool, account_id).await;
    let repository = PgMediaRepository::new(pool.clone());
    let owned = MediaId::generate();
    let others = MediaId::generate();
    let unowned = MediaId::generate();
    let missing = MediaId::generate();
    for (id, uploader) in [(owned, profile_id), (others, other_profile_id)] {
        cleanup.track_media(id.as_uuid());
        repository
            .create(new_media(id, MediaKind::Image, uploader, account_id))
            .await
            .unwrap();
    }
    cleanup.track_media(unowned.as_uuid());
    sqlx::query("INSERT INTO media.files (id, media_type) VALUES ($1, 'image')")
        .bind(unowned.as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    let ids = repository
        .owned_ids(
            ProfileId::new(profile_id),
            &[owned, others, unowned, missing],
        )
        .await
        .unwrap();

    assert_eq!(ids, vec![owned]);
    assert!(
        repository
            .owned_ids(ProfileId::new(profile_id), &[])
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;
    let repository = PgMediaRepository::new(pool);
    let id = MediaId::generate();
    let new = new_media(id, MediaKind::Image, Uuid::now_v7(), Uuid::now_v7());

    let errors = [
        repository.find(id).await.unwrap_err(),
        repository.create(new).await.unwrap_err(),
        repository.delete(id).await.unwrap_err(),
        repository.find_many(&[id]).await.unwrap_err(),
        repository
            .owned_ids(ProfileId::new(Uuid::now_v7()), &[id])
            .await
            .unwrap_err(),
    ];

    for error in &errors {
        assert_eq!(error.to_string(), sqlx::Error::PoolClosed.to_string());
        let mut chain: Option<&(dyn Error + 'static)> = Some(error);
        while let Some(link) = chain {
            assert!(link.downcast_ref::<sqlx::Error>().is_none(), "{link}");
            chain = link.source();
        }
    }
}

#[tokio::test]
async fn cleanup_removes_the_rows_it_tracked_when_dropped() {
    let pool = pool().await;
    let repository = PgMediaRepository::new(pool.clone());
    let media_id = MediaId::generate();
    let (account_id, profile_id) = {
        let cleanup = Cleanup::new();
        let (account_id, profile_id) = cleanup.create_profile(&pool).await;
        cleanup.track_media(media_id.as_uuid());
        repository
            .create(new_media(
                media_id,
                MediaKind::Image,
                profile_id,
                account_id,
            ))
            .await
            .unwrap();
        (account_id, profile_id)
    };

    assert!(repository.find(media_id).await.unwrap().is_none());
    let profiles = "SELECT count(*) FROM profile.profiles WHERE id = $1";
    let accounts = "SELECT count(*) FROM identity.accounts WHERE id = $1";
    assert_eq!(count(&pool, profiles, profile_id).await, 0);
    assert_eq!(count(&pool, accounts, account_id).await, 0);
}
