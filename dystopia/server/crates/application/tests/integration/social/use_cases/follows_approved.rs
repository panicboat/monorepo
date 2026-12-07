use std::sync::atomic::Ordering;

use crate::social::support::{BLOCKED_BY_VIEWER, Fixture, OTHER, VIEWER, profile};

#[tokio::test]
async fn follows_approved_is_true_for_an_approved_follow() {
    let fx = Fixture::new();
    fx.follows.add_approved(profile(VIEWER), profile(OTHER));

    let approved = fx
        .follows_approved()
        .call(profile(VIEWER), profile(OTHER))
        .await
        .unwrap();

    assert!(approved);
}

#[tokio::test]
async fn follows_approved_is_false_for_a_pending_follow() {
    let fx = Fixture::new();
    fx.follows.add_pending(profile(VIEWER), profile(OTHER));

    let approved = fx
        .follows_approved()
        .call(profile(VIEWER), profile(OTHER))
        .await
        .unwrap();

    assert!(!approved);
}

#[tokio::test]
async fn follows_approved_ignores_the_other_direction_and_other_followees() {
    let fx = Fixture::new();
    fx.follows.add_approved(profile(OTHER), profile(VIEWER));
    fx.follows
        .add_approved(profile(VIEWER), profile(BLOCKED_BY_VIEWER));

    let approved = fx
        .follows_approved()
        .call(profile(VIEWER), profile(OTHER))
        .await
        .unwrap();

    assert!(!approved);
}

#[tokio::test]
async fn follows_approved_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .follows_approved()
        .call(profile(VIEWER), profile(OTHER))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
