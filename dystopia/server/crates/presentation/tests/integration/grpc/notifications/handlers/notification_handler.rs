use std::sync::atomic::Ordering;

use presentation::grpc::stub::notifications::v1 as pb;
use tonic::{Code, Status};

use crate::grpc::notifications::support::{
    ACCOUNT_WITHOUT_PROFILE, AUTH, Actor, ENDPOINT, NOTIFIER, NotificationHarness, OTHER, OWNER,
    OWNER_SECOND, P256DH,
};
use crate::support::with_headers;

const REGISTER_REFUSED: &str = "この端末の通知を登録できませんでした";

fn assert_status(status: &Status, code: Code, message: &str, scenario: &str) {
    assert_eq!(status.code(), code, "{scenario}: {status:?}");
    assert_eq!(status.message(), message, "{scenario}: {status:?}");
}

fn register_request(
    endpoint: &str,
    p256dh: &str,
    auth: &str,
) -> pb::RegisterPushSubscriptionRequest {
    pb::RegisterPushSubscriptionRequest {
        endpoint: endpoint.to_string(),
        p256dh: p256dh.to_string(),
        auth: auth.to_string(),
    }
}

fn mixed_preferences() -> pb::NotificationPreferences {
    pb::NotificationPreferences {
        comment: false,
        like: true,
        reply: false,
        follow: true,
        mention: false,
        message: true,
        footprint_unread_badge: false,
        footprints_record_my_visits: true,
        quote: false,
    }
}

impl NotificationHarness {
    async fn register(
        &self,
        actor: Actor,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
    ) -> Result<(), Status> {
        self.client()
            .register_push_subscription(
                self.as_profile(actor, register_request(endpoint, p256dh, auth)),
            )
            .await?;
        Ok(())
    }

    async fn register_default(&self, actor: Actor) {
        self.register(actor, ENDPOINT, P256DH, AUTH).await.unwrap();
    }

    async fn status(&self, actor: Actor, endpoint: &str) -> bool {
        let message = pb::GetPushSubscriptionStatusRequest {
            endpoint: endpoint.to_string(),
        };
        self.client()
            .get_push_subscription_status(self.as_profile(actor, message))
            .await
            .unwrap()
            .into_inner()
            .subscribed
    }

    async fn claim(&self, account: &str, endpoint: &str) -> Result<(), Status> {
        let message = pb::ClaimPushEndpointRequest {
            endpoint: endpoint.to_string(),
        };
        self.client()
            .claim_push_endpoint(self.as_account(account, message))
            .await?;
        Ok(())
    }

    async fn push_config(&self, account: &str) -> Result<String, Status> {
        let response = self
            .client()
            .get_push_config(self.as_account(account, pb::GetPushConfigRequest {}))
            .await?;
        Ok(response.into_inner().vapid_public_key)
    }

    async fn list(
        &self,
        actor: Actor,
        limit: i32,
    ) -> Result<pb::ListNotificationsResponse, Status> {
        let message = pb::ListNotificationsRequest {
            limit,
            cursor: String::new(),
        };
        let response = self
            .client()
            .list_notifications(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn unread_count(&self, actor: Actor) -> Result<i32, Status> {
        let response = self
            .client()
            .get_unread_count(self.as_profile(actor, pb::GetUnreadCountRequest {}))
            .await?;
        Ok(response.into_inner().count)
    }

    async fn subscribed_keys(&self, actor: Actor) -> Vec<(String, String, String, String)> {
        self.subscribed(actor)
            .await
            .into_iter()
            .map(|row| (row.account.to_string(), row.endpoint, row.p256dh, row.auth))
            .collect()
    }
}

#[tokio::test]
async fn saves_and_returns_the_preferences() {
    let harness = NotificationHarness::new();
    let input = mixed_preferences();
    let mut client = harness.client();

    let saved = client
        .update_notification_preferences(harness.as_profile(
            OWNER,
            pb::UpdateNotificationPreferencesRequest {
                preferences: Some(input),
            },
        ))
        .await
        .unwrap()
        .into_inner()
        .preferences;
    let fetched = client
        .get_notification_preferences(
            harness.as_profile(OWNER, pb::GetNotificationPreferencesRequest {}),
        )
        .await
        .unwrap()
        .into_inner()
        .preferences;

    assert_eq!(saved, Some(input));
    assert_eq!(fetched, Some(input));
}

#[tokio::test]
async fn returns_every_preference_turned_on_for_a_profile_that_has_saved_none() {
    let harness = NotificationHarness::new();

    let fetched = harness
        .client()
        .get_notification_preferences(
            harness.as_profile(OWNER, pb::GetNotificationPreferencesRequest {}),
        )
        .await
        .unwrap()
        .into_inner()
        .preferences;

    assert_eq!(
        fetched,
        Some(pb::NotificationPreferences {
            comment: true,
            like: true,
            reply: true,
            follow: true,
            mention: true,
            message: true,
            footprint_unread_badge: true,
            footprints_record_my_visits: true,
            quote: true,
        })
    );
}

#[tokio::test]
async fn returns_the_vapid_public_key_or_an_empty_one_when_push_is_not_configured() {
    let configured = NotificationHarness::new();
    let unconfigured = NotificationHarness::new().without_sender();

    assert_eq!(
        configured.push_config(OWNER.account).await.unwrap(),
        "BFakeVapidPublicKey"
    );
    assert_eq!(unconfigured.push_config(OWNER.account).await.unwrap(), "");
}

#[tokio::test]
async fn push_config_needs_only_an_account() {
    let harness = NotificationHarness::new();

    let key = harness.push_config(ACCOUNT_WITHOUT_PROFILE).await.unwrap();
    let ambiguous = harness.push_config(OWNER.account).await.unwrap();

    assert_eq!(key, "BFakeVapidPublicKey");
    assert_eq!(ambiguous, "BFakeVapidPublicKey");
}

#[tokio::test]
async fn registers_a_subscription_for_the_acting_profile() {
    let harness = NotificationHarness::new();

    harness.register_default(OWNER).await;

    assert_eq!(
        harness.subscribed_keys(OWNER).await,
        vec![(
            OWNER.account.to_string(),
            ENDPOINT.to_string(),
            P256DH.to_string(),
            AUTH.to_string()
        )]
    );
}

#[tokio::test]
async fn keeps_a_row_per_profile_and_gives_the_endpoint_to_the_account_that_registered_it_last() {
    let harness = NotificationHarness::new();

    harness.register_default(OWNER).await;
    harness
        .register(OWNER, ENDPOINT, "BRotated", "rotatedAuth")
        .await
        .unwrap();
    harness
        .register(OWNER_SECOND, ENDPOINT, "BSecond", "secondAuth")
        .await
        .unwrap();
    assert_eq!(harness.subscribed(OWNER).await.len(), 1);
    assert_eq!(harness.subscribed(OWNER_SECOND).await.len(), 1);
    harness
        .register(OTHER, ENDPOINT, "BOther", "otherAuth")
        .await
        .unwrap();

    assert!(harness.subscribed(OWNER).await.is_empty());
    assert!(harness.subscribed(OWNER_SECOND).await.is_empty());
    assert_eq!(
        harness.subscribed_keys(OTHER).await,
        vec![(
            OTHER.account.to_string(),
            ENDPOINT.to_string(),
            "BOther".to_string(),
            "otherAuth".to_string()
        )]
    );
}

#[tokio::test]
async fn accepts_each_known_push_service() {
    let harness = NotificationHarness::new();
    let endpoints = [
        "https://fcm.googleapis.com/fcm/send/a",
        "https://web.push.apple.com/b",
        "https://api.push.apple.com/c",
        "https://updates.push.services.mozilla.com/wpush/v2/d",
        "https://wns2-par02p.notify.windows.com/w/?token=e",
    ];

    for endpoint in endpoints {
        harness
            .register(OWNER, endpoint, P256DH, AUTH)
            .await
            .unwrap();
    }

    assert_eq!(harness.subscribed(OWNER).await.len(), endpoints.len());
}

#[tokio::test]
async fn rejects_endpoints_outside_the_known_push_services_and_malformed_keys() {
    let harness = NotificationHarness::new();
    let long = format!("https://fcm.googleapis.com/{}", "a".repeat(2048));
    let endpoints = [
        "http://fcm.googleapis.com/fcm/send/a",
        "https://evil.example/fcm.googleapis.com",
        "https://fcm.googleapis.com.evil.example/a",
        "https://169.254.169.254/latest",
        "https://fcm.googleapis.com:8443/a",
        "https://user@fcm.googleapis.com/a",
        long.as_str(),
        "not a url",
    ];

    for endpoint in endpoints {
        let status = harness
            .register(OWNER, endpoint, P256DH, AUTH)
            .await
            .unwrap_err();
        assert_status(&status, Code::InvalidArgument, REGISTER_REFUSED, endpoint);
    }
    for (p256dh, auth) in [("", AUTH), (P256DH, "bad key!")] {
        let status = harness
            .register(OWNER, ENDPOINT, p256dh, auth)
            .await
            .unwrap_err();
        assert_status(&status, Code::InvalidArgument, REGISTER_REFUSED, auth);
    }

    assert!(harness.subscribed(OWNER).await.is_empty());
}

#[tokio::test]
async fn unregisters_only_the_acting_profiles_subscription() {
    let harness = NotificationHarness::new();
    harness.register_default(OWNER).await;
    harness.register_default(OWNER_SECOND).await;

    harness
        .client()
        .unregister_push_subscription(harness.as_profile(
            OWNER_SECOND,
            pb::UnregisterPushSubscriptionRequest {
                endpoint: ENDPOINT.to_string(),
            },
        ))
        .await
        .unwrap();

    assert_eq!(harness.subscribed(OWNER).await.len(), 1);
    assert!(harness.subscribed(OWNER_SECOND).await.is_empty());
}

#[tokio::test]
async fn reports_whether_the_acting_profile_is_registered_on_the_endpoint() {
    let harness = NotificationHarness::new();
    harness.register_default(OWNER).await;

    assert!(harness.status(OWNER, ENDPOINT).await);
    assert!(
        !harness
            .status(OWNER, "https://fcm.googleapis.com/fcm/send/device-2")
            .await
    );
    assert!(!harness.status(OWNER_SECOND, ENDPOINT).await);
}

#[tokio::test]
async fn deletes_the_rows_of_other_accounts_on_the_endpoint_when_an_account_claims_it() {
    let harness = NotificationHarness::new();
    let other_device = "https://fcm.googleapis.com/fcm/send/device-2";
    harness.register_default(OWNER).await;
    harness
        .register(OTHER, other_device, P256DH, AUTH)
        .await
        .unwrap();

    harness.claim(OTHER.account, ENDPOINT).await.unwrap();

    assert!(harness.subscribed(OWNER).await.is_empty());
    assert_eq!(harness.subscribed(OTHER).await.len(), 1);
}

#[tokio::test]
async fn claims_an_endpoint_for_an_account_without_a_profile() {
    let harness = NotificationHarness::new();
    harness.register_default(OWNER).await;

    harness
        .claim(ACCOUNT_WITHOUT_PROFILE, ENDPOINT)
        .await
        .unwrap();

    assert!(harness.subscribed(OWNER).await.is_empty());
}

#[tokio::test]
async fn requires_an_active_profile_to_register() {
    let harness = NotificationHarness::new();

    let status = harness
        .client()
        .register_push_subscription(
            harness.as_account(OWNER.account, register_request(ENDPOINT, P256DH, AUTH)),
        )
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::FailedPrecondition);
}

#[tokio::test]
async fn requires_a_signed_in_account() {
    let harness = NotificationHarness::new();
    let mut client = harness.client();

    let register = client
        .register_push_subscription(with_headers(register_request(ENDPOINT, P256DH, AUTH), &[]))
        .await
        .unwrap_err();
    let claim = client
        .claim_push_endpoint(with_headers(
            pb::ClaimPushEndpointRequest {
                endpoint: ENDPOINT.to_string(),
            },
            &[],
        ))
        .await
        .unwrap_err();
    let config = client
        .get_push_config(with_headers(pb::GetPushConfigRequest {}, &[]))
        .await
        .unwrap_err();

    for (status, rpc) in [(register, "register"), (claim, "claim"), (config, "config")] {
        assert_status(
            &status,
            Code::Unauthenticated,
            "Authentication required",
            rpc,
        );
    }
}

#[tokio::test]
async fn lists_the_notifications_with_the_unread_count() {
    let harness = NotificationHarness::new();
    let older = harness.notify(OWNER, NOTIFIER, 10);
    let newer = harness.notify(OWNER, OTHER, 5);

    let listed = harness.list(OWNER, 0).await.unwrap();

    let ids: Vec<String> = listed
        .notifications
        .iter()
        .map(|row| row.id.clone())
        .collect();
    assert_eq!(ids, vec![newer.id.to_string(), older.id.to_string()]);
    assert_eq!(
        listed.notifications[0]
            .latest_actor
            .as_ref()
            .unwrap()
            .profile_id,
        OTHER.profile
    );
    assert_eq!(listed.unread_count, 2);
    assert!(!listed.has_more);
    assert_eq!(listed.next_cursor, "");
}

#[tokio::test]
async fn reads_a_zero_or_negative_limit_as_twenty() {
    let harness = NotificationHarness::new();
    for minutes_ago in 0..25 {
        harness.notify(OWNER, NOTIFIER, minutes_ago);
    }

    for limit in [0, -1] {
        let listed = harness.list(OWNER, limit).await.unwrap();

        assert_eq!(listed.notifications.len(), 20, "{limit}");
        assert!(listed.has_more, "{limit}");
        assert!(!listed.next_cursor.is_empty(), "{limit}");
    }
}

#[tokio::test]
async fn marks_one_notification_and_then_all_of_them_read() {
    let harness = NotificationHarness::new();
    let first = harness.notify(OWNER, NOTIFIER, 10);
    harness.notify(OWNER, OTHER, 5);
    harness.notify(OWNER, OTHER, 1);
    let mut client = harness.client();

    client
        .mark_read(harness.as_profile(
            OWNER,
            pb::MarkReadRequest {
                id: first.id.to_string(),
            },
        ))
        .await
        .unwrap();
    let after_one = harness.unread_count(OWNER).await.unwrap();
    let affected = client
        .mark_all_read(harness.as_profile(OWNER, pb::MarkAllReadRequest {}))
        .await
        .unwrap()
        .into_inner()
        .affected;

    assert_eq!(after_one, 2);
    assert_eq!(affected, 2);
    assert_eq!(harness.unread_count(OWNER).await.unwrap(), 0);
    assert!(
        harness
            .notifications
            .stored(first.id)
            .unwrap()
            .read_at
            .is_some()
    );
}

#[tokio::test]
async fn every_use_case_error_maps_to_ruby_status() {
    let harness = NotificationHarness::new();
    let notification = harness.notify(OWNER, NOTIFIER, 1);
    harness.notifications.erroring.store(true, Ordering::SeqCst);
    harness.preferences.erroring.store(true, Ordering::SeqCst);
    harness.subscriptions.erroring.store(true, Ordering::SeqCst);
    let mut client = harness.client();
    let endpoint = || ENDPOINT.to_string();

    let failures: Vec<(&str, Status)> = vec![
        ("list", harness.list(OWNER, 0).await.unwrap_err()),
        ("unread", harness.unread_count(OWNER).await.unwrap_err()),
        (
            "mark_read",
            client
                .mark_read(harness.as_profile(
                    OWNER,
                    pb::MarkReadRequest {
                        id: notification.id.to_string(),
                    },
                ))
                .await
                .unwrap_err(),
        ),
        (
            "mark_all_read",
            client
                .mark_all_read(harness.as_profile(OWNER, pb::MarkAllReadRequest {}))
                .await
                .unwrap_err(),
        ),
        (
            "get_preferences",
            client
                .get_notification_preferences(
                    harness.as_profile(OWNER, pb::GetNotificationPreferencesRequest {}),
                )
                .await
                .unwrap_err(),
        ),
        (
            "update_preferences",
            client
                .update_notification_preferences(harness.as_profile(
                    OWNER,
                    pb::UpdateNotificationPreferencesRequest {
                        preferences: Some(mixed_preferences()),
                    },
                ))
                .await
                .unwrap_err(),
        ),
        (
            "register",
            harness
                .register(OWNER, ENDPOINT, P256DH, AUTH)
                .await
                .unwrap_err(),
        ),
        (
            "unregister",
            client
                .unregister_push_subscription(harness.as_profile(
                    OWNER,
                    pb::UnregisterPushSubscriptionRequest {
                        endpoint: endpoint(),
                    },
                ))
                .await
                .unwrap_err(),
        ),
        (
            "status",
            client
                .get_push_subscription_status(harness.as_profile(
                    OWNER,
                    pb::GetPushSubscriptionStatusRequest {
                        endpoint: endpoint(),
                    },
                ))
                .await
                .unwrap_err(),
        ),
        (
            "claim",
            harness.claim(OWNER.account, ENDPOINT).await.unwrap_err(),
        ),
    ];

    for (rpc, status) in &failures {
        assert_status(status, Code::Internal, "Internal error", rpc);
    }
    let invalid = harness
        .register(OWNER, "not a url", P256DH, AUTH)
        .await
        .unwrap_err();
    assert_status(&invalid, Code::InvalidArgument, REGISTER_REFUSED, "invalid");
}

#[tokio::test]
async fn refuses_an_update_without_preferences_instead_of_turning_every_one_off() {
    let harness = NotificationHarness::new();

    let status = harness
        .client()
        .update_notification_preferences(harness.as_profile(
            OWNER,
            pb::UpdateNotificationPreferencesRequest { preferences: None },
        ))
        .await
        .unwrap_err();

    assert_status(&status, Code::Internal, "Internal error", "missing");
    assert_eq!(harness.preferences.stored(OWNER.profile_id()), None);
}
