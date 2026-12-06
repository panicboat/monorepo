use std::process::Command;

use application::notifications::ports::Notification;
use domain::notifications::values::{NotificationId, NotificationType};
use domain::profile::values::ProfileId;
use presentation::grpc::stub::notifications::v1 as pb;
use presentation::grpc::stub::notifications::v1::notification_service_client::NotificationServiceClient;
use sqlx::types::chrono::Utc;
use testing::shared::postgres::{Cleanup, database_url, pool};
use tonic::Request;
use tonic::transport::Channel;
use uuid::Uuid;

use crate::support::{Serving, as_profile, serve, server};

// The key of infrastructure's web_push tests, in the EC PRIVATE KEY form OpenTofu's tls_private_key writes.
const VAPID_PRIVATE_KEY: &str = "-----BEGIN EC PRIVATE KEY-----
MHcCAQEEIB6579xfYvFinELAftPcLeKVrycHfixjqpAEOHLYFywkoAoGCCqGSM49
AwEHoUQDQgAEGqTCnw8kzvg5BnAupT07jKLmDI2vsME3LXNe21YsDrBOB4dDmpHl
J0pq8UMO9OVW54Fq5QsHyMsYo3bbzflpsw==
-----END EC PRIVATE KEY-----
";
const VAPID_PUBLIC_KEY: &str =
    "BBqkwp8PJM74OQZwLqU9O4yi5gyNr7DBNy1zXttWLA6wTgeHQ5qR5SdKavFDDvTlVueBauULB8jLGKN22835abM";
const VAPID_SUBJECT: &str = "https://dystopia.test";

fn configured(vapid: &[(&str, &str)]) -> Command {
    let mut command = server();
    command
        .env("DATABASE_URL", database_url())
        .env("SERVER_BIND_ADDRESS", "127.0.0.1:0");
    for (key, value) in vapid {
        command.env(key, value);
    }
    command
}

async fn client(serving: &Serving) -> NotificationServiceClient<Channel> {
    NotificationServiceClient::connect(format!("http://{}", serving.address))
        .await
        .unwrap()
}

fn as_account<T>(message: T, account: Uuid) -> Request<T> {
    let mut request = Request::new(message);
    request
        .metadata_mut()
        .insert("x-user-id", account.to_string().parse().unwrap());
    request
}

async fn push_config(vapid: &[(&str, &str)]) -> String {
    let serving = serve(&mut configured(vapid));
    client(&serving)
        .await
        .get_push_config(as_account(pb::GetPushConfigRequest {}, Uuid::now_v7()))
        .await
        .unwrap()
        .into_inner()
        .vapid_public_key
}

#[tokio::test]
async fn offers_the_public_key_of_the_configured_vapid_key_to_an_account_without_a_profile() {
    let key = push_config(&[
        ("VAPID_PRIVATE_KEY", VAPID_PRIVATE_KEY),
        ("VAPID_SUBJECT", VAPID_SUBJECT),
    ])
    .await;

    assert_eq!(key, VAPID_PUBLIC_KEY);
}

#[tokio::test]
async fn offers_an_empty_key_unless_both_vapid_settings_are_set() {
    let cases: [&[(&str, &str)]; 4] = [
        &[],
        &[("VAPID_PRIVATE_KEY", VAPID_PRIVATE_KEY)],
        &[("VAPID_SUBJECT", VAPID_SUBJECT)],
        &[
            ("VAPID_PRIVATE_KEY", " \n"),
            ("VAPID_SUBJECT", VAPID_SUBJECT),
        ],
    ];

    for vapid in cases {
        assert_eq!(push_config(vapid).await, "", "{vapid:?}");
    }
}

#[tokio::test]
async fn serves_the_notification_rpcs_over_the_database() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account, profile) = cleanup.create_profile(&pool).await;
    let (_, notifier) = cleanup.create_profile(&pool).await;
    cleanup.track_notification_profile(profile);
    let notification = Notification {
        id: NotificationId::new(Uuid::now_v7()),
        recipient: ProfileId::new(profile),
        kind: NotificationType::Follow,
        target_resource_id: Uuid::now_v7().to_string(),
        actor_count: 1,
        latest_actor: ProfileId::new(notifier),
        latest_event_at: Utc::now(),
        read_at: None,
        target_post_id: None,
    };
    cleanup.insert_notification(&pool, &notification).await;
    let serving = serve(&mut configured(&[]));
    let mut client = client(&serving).await;
    let endpoint = format!("https://fcm.googleapis.com/fcm/send/{}", Uuid::now_v7());

    let listed = client
        .list_notifications(as_profile(
            pb::ListNotificationsRequest::default(),
            account,
            profile,
        ))
        .await
        .unwrap()
        .into_inner();
    client
        .register_push_subscription(as_profile(
            pb::RegisterPushSubscriptionRequest {
                endpoint: endpoint.clone(),
                p256dh: "BNcRdreALRFX".to_string(),
                auth: "tBHItJI5svbpez7KI4CCXg".to_string(),
            },
            account,
            profile,
        ))
        .await
        .unwrap();
    let status = |endpoint: String| {
        as_profile(
            pb::GetPushSubscriptionStatusRequest { endpoint },
            account,
            profile,
        )
    };
    let registered = client
        .get_push_subscription_status(status(endpoint.clone()))
        .await
        .unwrap()
        .into_inner()
        .subscribed;
    client
        .claim_push_endpoint(as_account(
            pb::ClaimPushEndpointRequest {
                endpoint: endpoint.clone(),
            },
            Uuid::now_v7(),
        ))
        .await
        .unwrap();
    let claimed_away = client
        .get_push_subscription_status(status(endpoint))
        .await
        .unwrap()
        .into_inner()
        .subscribed;

    assert_eq!(listed.notifications.len(), 1);
    assert_eq!(listed.notifications[0].id, notification.id.to_string());
    assert_eq!(
        listed.notifications[0].r#type,
        pb::NotificationType::Follow as i32
    );
    assert_eq!(
        listed.notifications[0]
            .latest_actor
            .as_ref()
            .unwrap()
            .profile_id,
        notifier.to_string()
    );
    assert_eq!(listed.unread_count, 1);
    assert!(registered);
    assert!(!claimed_away);
}
