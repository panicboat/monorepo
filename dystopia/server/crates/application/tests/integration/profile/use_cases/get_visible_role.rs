use std::sync::atomic::Ordering;

use application::profile::ports::ProfileRecord;
use domain::identity::values::Role;

use crate::profile::support::{
    ACCOUNT, Fixture, OTHER_ACCOUNT, OTHER_PROFILE, PROFILE, UNKNOWN_PROFILE, account, profile,
    record,
};

#[tokio::test]
async fn get_visible_role_returns_the_role_of_the_profiles_account() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.add(
        account(OTHER_ACCOUNT),
        ProfileRecord {
            role_code: 2,
            ..record(OTHER_PROFILE)
        },
    );
    let get_visible_role = fx.get_visible_role();

    assert_eq!(
        get_visible_role.call(profile(PROFILE)).await.unwrap(),
        Some(Role::Guest)
    );
    assert_eq!(
        get_visible_role.call(profile(OTHER_PROFILE)).await.unwrap(),
        Some(Role::Cast)
    );
}

#[tokio::test]
async fn get_visible_role_is_none_for_a_hidden_or_unknown_profile() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.hide_profile(profile(PROFILE));
    let get_visible_role = fx.get_visible_role();

    assert_eq!(get_visible_role.call(profile(PROFILE)).await.unwrap(), None);
    assert_eq!(
        get_visible_role
            .call(profile(UNKNOWN_PROFILE))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn get_visible_role_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_visible_role()
        .call(profile(PROFILE))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
