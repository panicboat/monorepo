use std::error::Error;

use application::profile::ports::{ProfileRecord, ProfileRepository, VisibleProfileRecord};
use domain::identity::values::{AccountId, Role};
use domain::media::values::MediaId;
use domain::profile::values::ProfileId;
use infrastructure::postgres::profile::PgProfileRepository;
use testing::shared::postgres::{
    Cleanup, deactivate_account, disable_profile, insert_cast, make_profile_private, pool,
    set_account_role, set_username, use_profile_media,
};
use uuid::Uuid;

fn account(id: Uuid) -> AccountId {
    AccountId::new(id)
}

fn profile(id: Uuid) -> ProfileId {
    ProfileId::new(id)
}

fn sorted(mut ids: Vec<ProfileId>) -> Vec<ProfileId> {
    ids.sort_by_key(ProfileId::as_uuid);
    ids
}

#[tokio::test]
async fn visible_ids_excludes_disabled_and_deactivated() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, visible_id) = cleanup.create_profile(&pool).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;
    let (deactivated_account_id, deactivated_id) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, deactivated_account_id).await;
    let (_, second_visible_id) = cleanup.create_profile(&pool).await;

    let ids = PgProfileRepository::new(pool)
        .visible_ids(&[
            profile(visible_id),
            profile(disabled_id),
            profile(deactivated_id),
            profile(second_visible_id),
            profile(Uuid::now_v7()),
        ])
        .await
        .unwrap();

    assert_eq!(
        sorted(ids),
        sorted(vec![profile(visible_id), profile(second_visible_id)])
    );
}

#[tokio::test]
async fn visible_ids_returns_nothing_for_no_ids() {
    let pool = pool().await;

    let ids = PgProfileRepository::new(pool).visible_ids(&[]).await;

    assert_eq!(ids.unwrap(), Vec::new());
}

#[tokio::test]
async fn visible_role_of_reads_account_role() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (_, guest_profile_id) = cleanup.create_profile(&pool).await;
    let (cast_account_id, cast_profile_id) = cleanup.create_profile(&pool).await;
    set_account_role(&pool, cast_account_id, 2).await;
    let (hidden_account_id, hidden_profile_id) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, hidden_account_id).await;
    let (_, disabled_profile_id) = cleanup.create_profile(&pool).await;
    disable_profile(&pool, disabled_profile_id).await;
    let repository = PgProfileRepository::new(pool);

    assert_eq!(
        repository
            .visible_role_of(profile(guest_profile_id))
            .await
            .unwrap(),
        Some(Role::Guest)
    );
    assert_eq!(
        repository
            .visible_role_of(profile(cast_profile_id))
            .await
            .unwrap(),
        Some(Role::Cast)
    );
    for hidden in [hidden_profile_id, disabled_profile_id, Uuid::now_v7()] {
        assert_eq!(
            repository.visible_role_of(profile(hidden)).await.unwrap(),
            None,
            "{hidden}"
        );
    }
}

#[tokio::test]
async fn account_of_reads_disabled_profiles() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;
    let (deactivated_account_id, deactivated_profile_id) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, deactivated_account_id).await;
    let repository = PgProfileRepository::new(pool);

    assert_eq!(
        repository.account_of(profile(profile_id)).await.unwrap(),
        Some(account(account_id))
    );
    assert_eq!(
        repository.account_of(profile(disabled_id)).await.unwrap(),
        Some(account(account_id))
    );
    assert_eq!(
        repository
            .account_of(profile(deactivated_profile_id))
            .await
            .unwrap(),
        Some(account(deactivated_account_id))
    );
    assert_eq!(
        repository
            .account_of(profile(Uuid::now_v7()))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn visible_locked_ids_returns_only_private_visible() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (_, locked_id) = cleanup.create_profile(&pool).await;
    make_profile_private(&pool, locked_id).await;
    let (_, public_id) = cleanup.create_profile(&pool).await;
    let (_, disabled_locked_id) = cleanup.create_profile(&pool).await;
    make_profile_private(&pool, disabled_locked_id).await;
    disable_profile(&pool, disabled_locked_id).await;
    let (deactivated_account_id, deactivated_locked_id) = cleanup.create_profile(&pool).await;
    make_profile_private(&pool, deactivated_locked_id).await;
    deactivate_account(&pool, deactivated_account_id).await;

    let ids = PgProfileRepository::new(pool)
        .visible_locked_ids(&[
            profile(locked_id),
            profile(public_id),
            profile(disabled_locked_id),
            profile(deactivated_locked_id),
            profile(Uuid::now_v7()),
        ])
        .await
        .unwrap();

    assert_eq!(ids, vec![profile(locked_id)]);
}

#[tokio::test]
async fn visible_records_reads_industry_and_role() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (cast_account_id, cast_id) = cleanup.create_profile(&pool).await;
    set_account_role(&pool, cast_account_id, 2).await;
    insert_cast(&pool, cast_id, "cabaret").await;
    make_profile_private(&pool, cast_id).await;
    let username = format!("u{}", &Uuid::now_v7().simple().to_string()[12..]);
    set_username(&pool, cast_id, &username).await;
    let avatar_id = Uuid::now_v7();
    use_profile_media(&pool, cast_id, Some(avatar_id), None).await;
    let (_, guest_id) = cleanup.create_profile(&pool).await;
    let (_, disabled_id) = cleanup.create_profile(&pool).await;
    disable_profile(&pool, disabled_id).await;

    let mut records = PgProfileRepository::new(pool)
        .visible_records(&[
            profile(cast_id),
            profile(guest_id),
            profile(disabled_id),
            profile(Uuid::now_v7()),
        ])
        .await
        .unwrap();

    records.sort_by_key(|record| record.id.as_uuid());
    let mut expected = vec![
        ProfileRecord {
            id: profile(cast_id),
            username: Some(username),
            display_name: Some("User".to_string()),
            avatar_media_id: Some(MediaId::new(avatar_id)),
            is_private: true,
            role_code: 2,
            industry: Some("cabaret".to_string()),
        },
        ProfileRecord {
            id: profile(guest_id),
            username: None,
            display_name: Some("User".to_string()),
            avatar_media_id: None,
            is_private: false,
            role_code: 1,
            industry: None,
        },
    ];
    expected.sort_by_key(|record| record.id.as_uuid());
    assert_eq!(records, expected);
}

#[tokio::test]
async fn visible_records_excludes_deactivated_accounts() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, account_id).await;

    let records = PgProfileRepository::new(pool)
        .visible_records(&[profile(profile_id)])
        .await;

    assert_eq!(records.unwrap(), Vec::new());
}

#[tokio::test]
async fn visible_profile_reads_the_account_and_names() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let username = format!("u{}", &Uuid::now_v7().simple().to_string()[12..]);
    set_username(&pool, profile_id, &username).await;

    let found = PgProfileRepository::new(pool)
        .visible_profile(profile(profile_id))
        .await
        .unwrap();

    assert_eq!(
        found,
        Some(VisibleProfileRecord {
            id: profile(profile_id),
            account: account(account_id),
            username: Some(username),
            display_name: Some("User".to_string()),
        })
    );
}

#[tokio::test]
async fn visible_profile_finds_nothing_for_hidden_or_unknown_profiles() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (_, disabled_id) = cleanup.create_profile(&pool).await;
    disable_profile(&pool, disabled_id).await;
    let (deactivated_account_id, deactivated_id) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, deactivated_account_id).await;
    let repository = PgProfileRepository::new(pool);

    for id in [disabled_id, deactivated_id, Uuid::now_v7()] {
        assert_eq!(
            repository.visible_profile(profile(id)).await.unwrap(),
            None,
            "{id}"
        );
    }
}

#[tokio::test]
async fn visible_ids_of_account_excludes_disabled_profiles_and_other_accounts() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, first_id) = cleanup.create_profile(&pool).await;
    let second_id = cleanup.add_profile(&pool, account_id).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;
    cleanup.create_profile(&pool).await;
    let repository = PgProfileRepository::new(pool);

    let ids = repository
        .visible_ids_of_account(account(account_id))
        .await
        .unwrap();

    assert_eq!(
        sorted(ids),
        sorted(vec![profile(first_id), profile(second_id)])
    );
}

#[tokio::test]
async fn visible_ids_of_account_returns_nothing_for_a_deactivated_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    deactivate_account(&pool, account_id).await;

    let ids = PgProfileRepository::new(pool)
        .visible_ids_of_account(account(account_id))
        .await;

    assert_eq!(ids.unwrap(), Vec::new());
}

#[tokio::test]
async fn hides_the_database_error_type_behind_the_port_error() {
    let pool = pool().await;
    pool.close().await;
    let repository = PgProfileRepository::new(pool);
    let id = profile(Uuid::now_v7());

    let errors = [
        repository.visible_ids(&[id]).await.unwrap_err(),
        repository.visible_role_of(id).await.unwrap_err(),
        repository.account_of(id).await.unwrap_err(),
        repository.visible_locked_ids(&[id]).await.unwrap_err(),
        repository.visible_records(&[id]).await.unwrap_err(),
        repository.visible_profile(id).await.unwrap_err(),
        repository
            .visible_ids_of_account(account(Uuid::now_v7()))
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
