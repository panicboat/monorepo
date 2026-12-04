use std::error::Error;

use application::profile::ports::CallerProfiles;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use infrastructure::postgres::profile::PgCallerProfiles;
use testing::shared::postgres::{Cleanup, deactivate_account, disable_profile, pool};
use uuid::Uuid;

fn account(id: Uuid) -> AccountId {
    AccountId::new(id)
}

fn profile(id: Uuid) -> ProfileId {
    ProfileId::new(id)
}

#[tokio::test]
async fn visible_of_returns_the_profile_when_the_account_has_exactly_one() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;

    let found = PgCallerProfiles::new(pool)
        .visible_of(account(account_id), 2)
        .await;

    assert_eq!(found.unwrap(), vec![profile(profile_id)]);
}

#[tokio::test]
async fn visible_of_returns_more_than_one_profile_when_the_account_has_several_visible_profiles() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, first_id) = cleanup.create_profile(&pool).await;
    let second_id = cleanup.add_profile(&pool, account_id).await;
    let third_id = cleanup.add_profile(&pool, account_id).await;

    let found = PgCallerProfiles::new(pool)
        .visible_of(account(account_id), 2)
        .await
        .unwrap();

    assert!(found.len() > 1, "{found:?}");
    let owned = [first_id, second_id, third_id].map(profile);
    assert!(found.iter().all(|id| owned.contains(id)), "{found:?}");
}

#[tokio::test]
async fn visible_of_returns_no_more_profiles_than_the_limit() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, first_id) = cleanup.create_profile(&pool).await;
    let second_id = cleanup.add_profile(&pool, account_id).await;
    let third_id = cleanup.add_profile(&pool, account_id).await;
    let lookup = PgCallerProfiles::new(pool);
    let owned = [first_id, second_id, third_id].map(profile);

    for (limit, expected) in [(1, 1), (2, 2), (3, 3)] {
        let found = lookup.visible_of(account(account_id), limit).await.unwrap();

        assert_eq!(found.len(), expected, "limit {limit}: {found:?}");
        assert!(found.iter().all(|id| owned.contains(id)), "{found:?}");
    }
}

#[tokio::test]
async fn visible_of_returns_nothing_without_a_visible_profile() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let lookup = PgCallerProfiles::new(pool.clone());

    assert_eq!(
        lookup.visible_of(account(Uuid::now_v7()), 2).await.unwrap(),
        Vec::new()
    );
    disable_profile(&pool, profile_id).await;
    assert_eq!(
        lookup.visible_of(account(account_id), 2).await.unwrap(),
        Vec::new()
    );
}

#[tokio::test]
async fn visible_of_returns_nothing_for_a_deactivated_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, account_id).await;

    let found = PgCallerProfiles::new(pool)
        .visible_of(account(account_id), 2)
        .await;

    assert_eq!(found.unwrap(), Vec::new());
}

#[tokio::test]
async fn visible_owner_of_returns_the_account_of_a_visible_profile_only() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let lookup = PgCallerProfiles::new(pool.clone());

    assert_eq!(
        lookup.visible_owner_of(profile(profile_id)).await.unwrap(),
        Some(account(account_id))
    );
    assert_eq!(
        lookup
            .visible_owner_of(profile(Uuid::now_v7()))
            .await
            .unwrap(),
        None
    );
    disable_profile(&pool, profile_id).await;
    assert_eq!(
        lookup.visible_owner_of(profile(profile_id)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;
    let lookup = PgCallerProfiles::new(pool);

    let errors = [
        lookup
            .visible_of(account(Uuid::now_v7()), 2)
            .await
            .unwrap_err(),
        lookup
            .visible_owner_of(profile(Uuid::now_v7()))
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
