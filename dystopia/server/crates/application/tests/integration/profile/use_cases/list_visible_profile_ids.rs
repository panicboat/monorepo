use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::profile::support::{
    ACCOUNT, Fixture, OTHER_PROFILE, PROFILE, SECOND_PROFILE, UNKNOWN_PROFILE, account, profile,
    record,
};

#[tokio::test]
async fn list_visible_profile_ids_returns_only_visible_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.add(account(ACCOUNT), record(SECOND_PROFILE));
    fx.profiles.add(account(ACCOUNT), record(OTHER_PROFILE));
    fx.profiles.hide_profile(profile(SECOND_PROFILE));

    let visible = fx
        .list_visible_profile_ids()
        .call(&[
            profile(PROFILE),
            profile(SECOND_PROFILE),
            profile(UNKNOWN_PROFILE),
            profile(PROFILE),
        ])
        .await
        .unwrap();

    assert_eq!(visible, HashSet::from([profile(PROFILE)]));
}

#[tokio::test]
async fn list_visible_profile_ids_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let visible = fx.list_visible_profile_ids().call(&[]).await.unwrap();

    assert!(visible.is_empty());
}

#[tokio::test]
async fn list_visible_profile_ids_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_visible_profile_ids()
        .call(&[profile(PROFILE)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
