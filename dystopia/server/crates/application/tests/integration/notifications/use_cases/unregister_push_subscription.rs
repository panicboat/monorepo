use std::sync::atomic::Ordering;

use crate::notifications::support::{
    Fixture, RECIPIENT, RECIPIENT_ACCOUNT, SIBLING, endpoint, profile,
};

#[tokio::test]
async fn unregister_push_subscription_keeps_the_rows_of_other_profiles_on_the_endpoint() {
    let fx = Fixture::new();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "device-1").await;
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "device-1").await;

    fx.unregister_push_subscription()
        .call(profile(RECIPIENT), &endpoint("device-1"))
        .await
        .unwrap();

    assert!(fx.subscribed_endpoints(RECIPIENT).await.is_empty());
    assert_eq!(
        fx.subscribed_endpoints(SIBLING).await,
        vec![endpoint("device-1")]
    );
}

#[tokio::test]
async fn unregister_push_subscription_fails_with_port_when_the_delete_fails() {
    let fx = Fixture::new();
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .unregister_push_subscription()
        .call(profile(RECIPIENT), &endpoint("device-1"))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
