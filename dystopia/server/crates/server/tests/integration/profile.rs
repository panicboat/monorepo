use dystopia_server::grpc::caller::ProfileLookup;
use dystopia_server::slices::profile::visibility::ProfileVisibility;
use uuid::Uuid;

use crate::support::{Cleanup, deactivate_account, disable_profile, pool};

#[tokio::test]
async fn only_visible_id_of_returns_the_profile_when_the_account_has_exactly_one() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;

    let found = ProfileVisibility::new(pool)
        .only_visible_id_of(account_id)
        .await;

    assert_eq!(found.unwrap(), Some(profile_id));
}

#[tokio::test]
async fn only_visible_id_of_returns_none_when_the_account_has_several_visible_profiles() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    cleanup.add_profile(&pool, account_id).await;
    cleanup.add_profile(&pool, account_id).await;

    let found = ProfileVisibility::new(pool)
        .only_visible_id_of(account_id)
        .await;

    assert_eq!(found.unwrap(), None);
}

#[tokio::test]
async fn only_visible_id_of_returns_none_without_a_visible_profile() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let lookup = ProfileVisibility::new(pool.clone());

    assert_eq!(
        lookup.only_visible_id_of(Uuid::now_v7()).await.unwrap(),
        None
    );
    disable_profile(&pool, profile_id).await;
    assert_eq!(lookup.only_visible_id_of(account_id).await.unwrap(), None);
}

#[tokio::test]
async fn only_visible_id_of_returns_none_for_a_deactivated_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, account_id).await;

    let found = ProfileVisibility::new(pool)
        .only_visible_id_of(account_id)
        .await;

    assert_eq!(found.unwrap(), None);
}

#[tokio::test]
async fn visible_owner_of_returns_the_account_of_a_visible_profile_only() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let lookup = ProfileVisibility::new(pool.clone());

    assert_eq!(
        lookup.visible_owner_of(profile_id).await.unwrap(),
        Some(account_id)
    );
    assert_eq!(lookup.visible_owner_of(Uuid::now_v7()).await.unwrap(), None);
    disable_profile(&pool, profile_id).await;
    assert_eq!(lookup.visible_owner_of(profile_id).await.unwrap(), None);
}
