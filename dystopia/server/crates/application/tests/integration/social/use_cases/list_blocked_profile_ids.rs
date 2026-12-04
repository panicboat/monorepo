use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::social::support::{
    BLOCKED_BY_VIEWER, BLOCKER_OF_VIEWER, Fixture, OTHER, VIEWER, profile,
};

#[tokio::test]
async fn list_blocked_profile_ids_returns_blocks_in_both_directions() {
    let fx = Fixture::new();
    fx.blocks.add(profile(VIEWER), profile(BLOCKED_BY_VIEWER));
    fx.blocks.add(profile(BLOCKER_OF_VIEWER), profile(VIEWER));
    fx.blocks.add(profile(OTHER), profile(BLOCKED_BY_VIEWER));

    let blocked = fx
        .list_blocked_profile_ids()
        .call(profile(VIEWER))
        .await
        .unwrap();

    assert_eq!(
        blocked,
        HashSet::from([profile(BLOCKED_BY_VIEWER), profile(BLOCKER_OF_VIEWER)])
    );
}

#[tokio::test]
async fn list_blocked_profile_ids_returns_nothing_without_blocks() {
    let fx = Fixture::new();

    let blocked = fx
        .list_blocked_profile_ids()
        .call(profile(VIEWER))
        .await
        .unwrap();

    assert!(blocked.is_empty());
}

#[tokio::test]
async fn list_blocked_profile_ids_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_blocked_profile_ids()
        .call(profile(VIEWER))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
