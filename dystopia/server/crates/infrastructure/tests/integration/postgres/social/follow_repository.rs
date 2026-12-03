use std::error::Error;

use application::social::ports::FollowRepository;
use domain::profile::values::ProfileId;
use infrastructure::postgres::social::PgFollowRepository;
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
async fn approved_followees_returns_only_approved_rows_among_the_given_ids() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let follower = Uuid::now_v7();
    let (approved, second_approved, pending, not_asked, followed_by_other) = (
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    );
    cleanup
        .insert_follow(&pool, follower, approved, "approved")
        .await;
    cleanup
        .insert_follow(&pool, follower, second_approved, "approved")
        .await;
    cleanup
        .insert_follow(&pool, follower, pending, "pending")
        .await;
    cleanup
        .insert_follow(&pool, follower, not_asked, "approved")
        .await;
    cleanup
        .insert_follow(&pool, Uuid::now_v7(), followed_by_other, "approved")
        .await;

    let ids = PgFollowRepository::new(pool)
        .approved_followees(
            profile(follower),
            &[
                profile(approved),
                profile(second_approved),
                profile(pending),
                profile(followed_by_other),
                profile(Uuid::now_v7()),
            ],
        )
        .await
        .unwrap();

    assert_eq!(
        sorted(ids),
        sorted(vec![profile(approved), profile(second_approved)])
    );
}

#[tokio::test]
async fn approved_followees_returns_nothing_for_no_ids() {
    let pool = pool().await;

    let ids = PgFollowRepository::new(pool)
        .approved_followees(profile(Uuid::now_v7()), &[])
        .await;

    assert_eq!(ids.unwrap(), Vec::new());
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;

    let error = PgFollowRepository::new(pool)
        .approved_followees(profile(Uuid::now_v7()), &[profile(Uuid::now_v7())])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), sqlx::Error::PoolClosed.to_string());
    let mut chain: Option<&(dyn Error + 'static)> = Some(&error);
    while let Some(link) = chain {
        assert!(link.downcast_ref::<sqlx::Error>().is_none(), "{link}");
        chain = link.source();
    }
}
