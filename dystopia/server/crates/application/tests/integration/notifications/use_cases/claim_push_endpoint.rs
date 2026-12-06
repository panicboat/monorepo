use std::sync::atomic::Ordering;

use application::notifications::ports::PushSubscription;

use crate::notifications::support::{
    ACTOR, ACTOR_ACCOUNT, Fixture, RECIPIENT, RECIPIENT_ACCOUNT, account, endpoint, profile,
};

#[tokio::test]
async fn claim_push_endpoint_drops_other_accounts_and_keeps_the_account() {
    let fx = Fixture::new();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "device-1").await;
    fx.subscriptions.insert(PushSubscription {
        endpoint: endpoint("device-1"),
        p256dh: "BKey".to_string(),
        auth: "auth".to_string(),
        account: account(ACTOR_ACCOUNT),
        profile: profile(ACTOR),
    });

    fx.claim_push_endpoint()
        .call(account(RECIPIENT_ACCOUNT), &endpoint("device-1"))
        .await
        .unwrap();

    assert!(fx.subscribed_endpoints(ACTOR).await.is_empty());
    assert_eq!(
        fx.subscribed_endpoints(RECIPIENT).await,
        vec![endpoint("device-1")]
    );
}

#[tokio::test]
async fn claim_push_endpoint_fails_with_port_when_the_delete_fails() {
    let fx = Fixture::new();
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .claim_push_endpoint()
        .call(account(RECIPIENT_ACCOUNT), &endpoint("device-1"))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
