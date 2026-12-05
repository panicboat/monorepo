use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::profile::support::{
    ACCOUNT, Fixture, OTHER_ACCOUNT, OTHER_PROFILE, PROFILE, SECOND_PROFILE, UNKNOWN_PROFILE,
    account, profile, record,
};

#[tokio::test]
async fn list_account_visible_profile_ids_returns_the_visible_profiles_of_the_account() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.add(account(ACCOUNT), record(SECOND_PROFILE));
    fx.profiles.add(account(ACCOUNT), record(UNKNOWN_PROFILE));
    fx.profiles
        .add(account(OTHER_ACCOUNT), record(OTHER_PROFILE));
    fx.profiles.hide_profile(profile(UNKNOWN_PROFILE));

    let ids = fx
        .list_account_visible_profile_ids()
        .call(account(ACCOUNT))
        .await
        .unwrap();

    assert_eq!(
        ids.into_iter().collect::<HashSet<_>>(),
        HashSet::from([profile(PROFILE), profile(SECOND_PROFILE)])
    );
}

#[tokio::test]
async fn list_account_visible_profile_ids_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_account_visible_profile_ids()
        .call(account(ACCOUNT))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
