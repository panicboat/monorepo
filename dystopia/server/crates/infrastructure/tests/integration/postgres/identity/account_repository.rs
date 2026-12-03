use std::error::Error;

use application::identity::ports::AccountRepository;
use domain::identity::values::{AccountId, Role};
use infrastructure::postgres::identity::PgAccountRepository;
use testing::shared::postgres::{Cleanup, deactivate_account, pool, set_account_role};
use uuid::Uuid;

fn account(id: Uuid) -> AccountId {
    AccountId::new(id)
}

#[tokio::test]
async fn role_of_reads_the_account_role() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (guest_id, _) = cleanup.create_profile(&pool).await;
    let (cast_id, _) = cleanup.create_profile(&pool).await;
    let (other_id, _) = cleanup.create_profile(&pool).await;
    set_account_role(&pool, cast_id, 2).await;
    set_account_role(&pool, other_id, 9).await;
    let repository = PgAccountRepository::new(pool);

    assert_eq!(
        repository.role_of(account(guest_id)).await.unwrap(),
        Some(Role::Guest)
    );
    assert_eq!(
        repository.role_of(account(cast_id)).await.unwrap(),
        Some(Role::Cast)
    );
    assert_eq!(
        repository.role_of(account(other_id)).await.unwrap(),
        Some(Role::Other)
    );
}

#[tokio::test]
async fn role_of_reads_deactivated_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, account_id).await;

    let role = PgAccountRepository::new(pool)
        .role_of(account(account_id))
        .await;

    assert_eq!(role.unwrap(), Some(Role::Guest));
}

#[tokio::test]
async fn role_of_is_none_for_an_unknown_account() {
    let pool = pool().await;

    let role = PgAccountRepository::new(pool)
        .role_of(account(Uuid::now_v7()))
        .await;

    assert_eq!(role.unwrap(), None);
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;

    let error = PgAccountRepository::new(pool)
        .role_of(account(Uuid::now_v7()))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), sqlx::Error::PoolClosed.to_string());
    let mut chain: Option<&(dyn Error + 'static)> = Some(&error);
    while let Some(link) = chain {
        assert!(link.downcast_ref::<sqlx::Error>().is_none(), "{link}");
        chain = link.source();
    }
}
