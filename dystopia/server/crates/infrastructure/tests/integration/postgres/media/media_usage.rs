use std::collections::HashSet;
use std::error::Error;

use application::media::ports::MediaUsage;
use domain::media::values::MediaId;
use infrastructure::postgres::media::PgMediaUsage;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool, use_profile_media};
use uuid::Uuid;

async fn count(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn ids(count: usize) -> Vec<MediaId> {
    (0..count).map(|_| MediaId::generate()).collect()
}

#[tokio::test]
async fn in_use_finds_each_referencing_table() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (_, profile_id) = cleanup.create_profile(&pool).await;
    let [post, comment, avatar, cover, event, unreferenced] = ids(6).try_into().unwrap();
    cleanup.attach_media_to_post(&pool, post.as_uuid()).await;
    cleanup
        .attach_media_to_comment(&pool, comment.as_uuid())
        .await;
    use_profile_media(
        &pool,
        profile_id,
        Some(avatar.as_uuid()),
        Some(cover.as_uuid()),
    )
    .await;
    cleanup
        .attach_media_to_review_event(&pool, event.as_uuid())
        .await;

    let found = PgMediaUsage::new(pool)
        .in_use(&[post, comment, avatar, cover, event, unreferenced])
        .await
        .unwrap();

    assert_eq!(found.len(), 5);
    assert_eq!(
        found.into_iter().collect::<HashSet<_>>(),
        HashSet::from([post, comment, avatar, cover, event])
    );
}

#[tokio::test]
async fn in_use_returns_an_id_once_when_several_rows_reference_it() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (_, profile_id) = cleanup.create_profile(&pool).await;
    let shared = MediaId::generate();
    cleanup.attach_media_to_post(&pool, shared.as_uuid()).await;
    cleanup.attach_media_to_post(&pool, shared.as_uuid()).await;
    use_profile_media(
        &pool,
        profile_id,
        Some(shared.as_uuid()),
        Some(shared.as_uuid()),
    )
    .await;

    let found = PgMediaUsage::new(pool).in_use(&[shared]).await.unwrap();

    assert_eq!(found, vec![shared]);
}

#[tokio::test]
async fn in_use_returns_nothing_for_unreferenced_ids_and_for_no_ids() {
    let pool = pool().await;
    let usage = PgMediaUsage::new(pool);

    assert!(usage.in_use(&ids(2)).await.unwrap().is_empty());
    assert!(usage.in_use(&[]).await.unwrap().is_empty());
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;

    let error = PgMediaUsage::new(pool).in_use(&ids(1)).await.unwrap_err();

    assert_eq!(error.to_string(), sqlx::Error::PoolClosed.to_string());
    let mut chain: Option<&(dyn Error + 'static)> = Some(&error);
    while let Some(link) = chain {
        assert!(link.downcast_ref::<sqlx::Error>().is_none(), "{link}");
        chain = link.source();
    }
}

#[tokio::test]
async fn cleanup_removes_the_post_and_review_rows_it_tracked_when_dropped() {
    let pool = pool().await;
    let [post, comment, event] = ids(3).try_into().unwrap();
    {
        let cleanup = Cleanup::new();
        cleanup.attach_media_to_post(&pool, post.as_uuid()).await;
        cleanup
            .attach_media_to_comment(&pool, comment.as_uuid())
            .await;
        cleanup
            .attach_media_to_review_event(&pool, event.as_uuid())
            .await;
    }

    for (sql, id) in [
        (
            "SELECT count(*) FROM post.post_media WHERE media_id = $1",
            post,
        ),
        (
            "SELECT count(*) FROM post.comment_media WHERE media_id = $1",
            comment,
        ),
        (
            "SELECT count(*) FROM review.event_media WHERE media_id = $1",
            event,
        ),
    ] {
        assert_eq!(count(&pool, sql, id.as_uuid()).await, 0, "{sql}");
    }
}
