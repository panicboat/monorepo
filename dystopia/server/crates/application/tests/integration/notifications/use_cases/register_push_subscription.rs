use std::sync::atomic::Ordering;

use application::notifications::ports::PushSubscriptionRepository;
use application::notifications::use_cases::RegisterPushSubscriptionError;

use crate::notifications::support::{
    Fixture, RECIPIENT, RECIPIENT_ACCOUNT, account, endpoint, profile,
};

#[tokio::test]
async fn register_push_subscription_stores_a_subscription_for_the_profile() {
    let fx = Fixture::new();

    fx.register_push_subscription()
        .call(
            account(RECIPIENT_ACCOUNT),
            profile(RECIPIENT),
            &endpoint("device-1"),
            "BKey",
            "auth",
        )
        .await
        .unwrap();

    let stored = fx
        .subscriptions
        .list_by_profile(profile(RECIPIENT))
        .await
        .unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|row| (
                row.account,
                row.endpoint.clone(),
                row.p256dh.clone(),
                row.auth.clone()
            ))
            .collect::<Vec<_>>(),
        vec![(
            account(RECIPIENT_ACCOUNT),
            endpoint("device-1"),
            "BKey".to_string(),
            "auth".to_string()
        )]
    );
}

#[tokio::test]
async fn register_push_subscription_rejects_an_unknown_push_service_without_storing() {
    let fx = Fixture::new();

    let error = fx
        .register_push_subscription()
        .call(
            account(RECIPIENT_ACCOUNT),
            profile(RECIPIENT),
            "https://evil.example/a",
            "BKey",
            "auth",
        )
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        RegisterPushSubscriptionError::Invalid("endpoint is not a known push service")
    ));
    assert!(fx.subscribed_endpoints(RECIPIENT).await.is_empty());
}

#[tokio::test]
async fn register_push_subscription_rejects_malformed_keys_without_storing() {
    let fx = Fixture::new();
    let use_case = fx.register_push_subscription();

    for (p256dh, auth) in [
        ("B Key", "auth"),
        ("BKey", ""),
        ("BKey", "auth==="),
        ("", "auth"),
    ] {
        let error = use_case
            .call(
                account(RECIPIENT_ACCOUNT),
                profile(RECIPIENT),
                &endpoint("device-1"),
                p256dh,
                auth,
            )
            .await
            .unwrap_err();

        assert!(
            matches!(
                error,
                RegisterPushSubscriptionError::Invalid("subscription keys are malformed")
            ),
            "{p256dh:?} {auth:?}"
        );
    }
    assert!(fx.subscribed_endpoints(RECIPIENT).await.is_empty());
}

#[tokio::test]
async fn register_push_subscription_fails_with_port_when_the_write_fails() {
    let fx = Fixture::new();
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .register_push_subscription()
        .call(
            account(RECIPIENT_ACCOUNT),
            profile(RECIPIENT),
            &endpoint("device-1"),
            "BKey",
            "auth",
        )
        .await
        .unwrap_err();

    assert!(matches!(error, RegisterPushSubscriptionError::Port(_)));
    assert_eq!(error.to_string(), "the connection closed");
}
