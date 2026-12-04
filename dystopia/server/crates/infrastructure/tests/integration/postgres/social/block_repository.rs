use std::error::Error;

use application::social::ports::BlockRepository;
use domain::profile::values::ProfileId;
use infrastructure::postgres::social::PgBlockRepository;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

fn profile(id: Uuid) -> ProfileId {
    ProfileId::new(id)
}

fn sorted(mut ids: Vec<ProfileId>) -> Vec<ProfileId> {
    ids.sort_by_key(ProfileId::as_uuid);
    ids
}

#[tokio::test]
async fn blocked_either_way_reads_both_directions() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (viewer, blocked_by_viewer, blocker_of_viewer, other) = (
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    );
    cleanup.insert_block(&pool, viewer, blocked_by_viewer).await;
    cleanup.insert_block(&pool, blocker_of_viewer, viewer).await;
    cleanup.insert_block(&pool, other, blocked_by_viewer).await;

    let ids = PgBlockRepository::new(pool)
        .blocked_either_way(profile(viewer))
        .await
        .unwrap();

    assert_eq!(
        sorted(ids),
        sorted(vec![profile(blocked_by_viewer), profile(blocker_of_viewer)])
    );
}

#[tokio::test]
async fn blocked_either_way_returns_a_mutually_blocked_profile_once() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (viewer, other) = (Uuid::now_v7(), Uuid::now_v7());
    cleanup.insert_block(&pool, viewer, other).await;
    cleanup.insert_block(&pool, other, viewer).await;

    let ids = PgBlockRepository::new(pool)
        .blocked_either_way(profile(viewer))
        .await
        .unwrap();

    assert_eq!(ids, vec![profile(other)]);
}

#[tokio::test]
async fn blocked_either_way_returns_nothing_without_blocks() {
    let pool = pool().await;

    let ids = PgBlockRepository::new(pool)
        .blocked_either_way(profile(Uuid::now_v7()))
        .await;

    assert_eq!(ids.unwrap(), Vec::new());
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;

    let error = PgBlockRepository::new(pool)
        .blocked_either_way(profile(Uuid::now_v7()))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), sqlx::Error::PoolClosed.to_string());
    let mut chain: Option<&(dyn Error + 'static)> = Some(&error);
    while let Some(link) = chain {
        assert!(link.downcast_ref::<sqlx::Error>().is_none(), "{link}");
        chain = link.source();
    }
}
