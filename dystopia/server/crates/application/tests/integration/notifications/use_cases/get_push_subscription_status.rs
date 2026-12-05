use std::sync::atomic::Ordering;

use crate::notifications::support::{
    Fixture, RECIPIENT, RECIPIENT_ACCOUNT, SIBLING, endpoint, profile,
};

#[tokio::test]
async fn get_push_subscription_status_is_true_when_the_profile_is_registered() {
    let fx = Fixture::new();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "device-1").await;

    let subscribed = fx
        .get_push_subscription_status()
        .call(profile(RECIPIENT), &endpoint("device-1"))
        .await
        .unwrap();

    assert!(subscribed);
}

#[tokio::test]
async fn get_push_subscription_status_is_false_when_only_another_profile_is_registered() {
    let fx = Fixture::new();
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "device-1").await;

    let subscribed = fx
        .get_push_subscription_status()
        .call(profile(RECIPIENT), &endpoint("device-1"))
        .await
        .unwrap();

    assert!(!subscribed);
}

#[tokio::test]
async fn get_push_subscription_status_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_push_subscription_status()
        .call(profile(RECIPIENT), &endpoint("device-1"))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
