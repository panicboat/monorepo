use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::social::support::{
    ACCOUNT, BLOCKED_BY_VIEWER, BLOCKER_OF_VIEWER, Fixture, INACTIVE, OTHER, UNKNOWN, VIEWER,
    account, profile, record,
};

#[tokio::test]
async fn reachable_includes_viewer_even_when_viewer_is_disabled() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(VIEWER));
    fx.profiles.hide_profile(profile(VIEWER));
    fx.profiles.add(account(ACCOUNT), record(OTHER));

    let reachable = fx
        .list_reachable_profile_ids()
        .call(profile(VIEWER), &[profile(VIEWER), profile(OTHER)])
        .await
        .unwrap();

    assert_eq!(reachable, HashSet::from([profile(VIEWER), profile(OTHER)]));
}

#[tokio::test]
async fn reachable_excludes_blocked_either_way() {
    let fx = Fixture::new();
    for id in [VIEWER, OTHER, BLOCKED_BY_VIEWER, BLOCKER_OF_VIEWER] {
        fx.profiles.add(account(ACCOUNT), record(id));
    }
    fx.blocks.add(profile(VIEWER), profile(BLOCKED_BY_VIEWER));
    fx.blocks.add(profile(BLOCKER_OF_VIEWER), profile(VIEWER));

    let reachable = fx
        .list_reachable_profile_ids()
        .call(
            profile(VIEWER),
            &[
                profile(OTHER),
                profile(BLOCKED_BY_VIEWER),
                profile(BLOCKER_OF_VIEWER),
            ],
        )
        .await
        .unwrap();

    assert_eq!(reachable, HashSet::from([profile(OTHER)]));
}

#[tokio::test]
async fn reachable_excludes_inactive_and_unknown_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(OTHER));
    fx.profiles.add(account(ACCOUNT), record(INACTIVE));
    fx.profiles.hide_profile(profile(INACTIVE));

    let reachable = fx
        .list_reachable_profile_ids()
        .call(
            profile(VIEWER),
            &[profile(OTHER), profile(INACTIVE), profile(UNKNOWN)],
        )
        .await
        .unwrap();

    assert_eq!(reachable, HashSet::from([profile(OTHER)]));
}

#[tokio::test]
async fn reachable_is_limited_to_the_given_ids() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(VIEWER));
    fx.profiles.add(account(ACCOUNT), record(OTHER));

    let reachable = fx
        .list_reachable_profile_ids()
        .call(profile(VIEWER), &[profile(OTHER)])
        .await
        .unwrap();

    assert_eq!(reachable, HashSet::from([profile(OTHER)]));
}

#[tokio::test]
async fn reachable_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let reachable = fx
        .list_reachable_profile_ids()
        .call(profile(VIEWER), &[])
        .await
        .unwrap();

    assert!(reachable.is_empty());
}

#[tokio::test]
async fn reachable_fails_with_port_when_the_profile_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_reachable_profile_ids()
        .call(profile(VIEWER), &[profile(OTHER)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn reachable_fails_with_port_when_the_block_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(OTHER));
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_reachable_profile_ids()
        .call(profile(VIEWER), &[profile(OTHER)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
