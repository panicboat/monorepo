use std::sync::Arc;

use application::media::use_cases::GetMediaFiles;
use application::notifications::ports::{
    Notification, PushSender, PushSubscription, PushSubscriptionRepository,
};
use application::notifications::use_cases::{
    ClaimPushEndpoint, GetPreferences, GetPushConfig, GetPushSubscriptionStatus, GetUnreadCount,
    ListNotifications, MarkAllRead, MarkRead, RegisterPushSubscription, UnregisterPushSubscription,
    UpdatePreferences,
};
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{ListVisibleProfileIds, ResolveCaller, SummarizeProfiles};
use chrono::{DateTime, Duration, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::notifications::values::{NotificationId, NotificationType};
use domain::profile::values::ProfileId;
use presentation::grpc::notifications::handlers::NotificationHandler;
use presentation::grpc::shared::Middleware;
use presentation::grpc::stub::notifications::v1::notification_service_client::NotificationServiceClient;
use presentation::grpc::stub::notifications::v1::notification_service_server::NotificationServiceServer;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::notifications::{
    FakeNotificationRepository, FakePreferenceRepository, FakePushSender,
    FakePushSubscriptionRepository,
};
use testing::profile::{FakeCallerProfiles, FakeProfileRepository};
use testing::shared::FixedClock;
use tonic::Request;
use uuid::Uuid;

use crate::support::with_headers;

pub type Service = Middleware<NotificationServiceServer<NotificationHandler>>;

#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub account: &'static str,
    pub profile: &'static str,
}

pub const OWNER: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000e1",
    profile: "0190a000-0000-7000-8000-000000000051",
};
pub const OWNER_SECOND: Actor = Actor {
    account: OWNER.account,
    profile: "0190a000-0000-7000-8000-000000000052",
};
pub const OTHER: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000e2",
    profile: "0190a000-0000-7000-8000-000000000053",
};
pub const NOTIFIER: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000e3",
    profile: "0190a000-0000-7000-8000-000000000054",
};
pub const ACCOUNT_WITHOUT_PROFILE: &str = "0190a000-0000-7000-8000-0000000000e4";

const ACTORS: [Actor; 4] = [OWNER, OWNER_SECOND, OTHER, NOTIFIER];

pub const ENDPOINT: &str = "https://fcm.googleapis.com/fcm/send/device-1";
pub const P256DH: &str = "BNcRdreALRFX";
pub const AUTH: &str = "tBHItJI5svbpez7KI4CCXg";

impl Actor {
    pub fn account_id(&self) -> AccountId {
        AccountId::parse(self.account).unwrap()
    }

    pub fn profile_id(&self) -> ProfileId {
        ProfileId::parse(self.profile).unwrap()
    }
}

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap()
}

pub struct NotificationHarness {
    pub callers: Arc<FakeCallerProfiles>,
    pub profiles: Arc<FakeProfileRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub notifications: Arc<FakeNotificationRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
    pub subscriptions: Arc<FakePushSubscriptionRepository>,
    pub sender: Option<Arc<dyn PushSender>>,
}

impl NotificationHarness {
    pub fn new() -> NotificationHarness {
        let harness = NotificationHarness {
            callers: Arc::new(FakeCallerProfiles::new()),
            profiles: Arc::new(FakeProfileRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
            notifications: Arc::new(FakeNotificationRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
            subscriptions: Arc::new(FakePushSubscriptionRepository::new()),
            sender: Some(Arc::new(FakePushSender::new())),
        };
        for (index, actor) in ACTORS.into_iter().enumerate() {
            harness.callers.add(actor.account_id(), actor.profile_id());
            harness.profiles.add(
                actor.account_id(),
                ProfileRecord {
                    id: actor.profile_id(),
                    username: Some(format!("user_{index}")),
                    display_name: Some(format!("User {index}")),
                    avatar_media_id: None,
                    is_private: false,
                    role_code: 1,
                    industry: None,
                },
            );
        }
        harness
    }

    pub fn without_sender(self) -> NotificationHarness {
        NotificationHarness {
            sender: None,
            ..self
        }
    }

    pub fn notify(&self, recipient: Actor, actor: Actor, minutes_ago: i64) -> Notification {
        self.notifications.insert(Notification {
            id: NotificationId::new(Uuid::now_v7()),
            recipient: recipient.profile_id(),
            kind: NotificationType::Like,
            target_resource_id: Uuid::now_v7().to_string(),
            actor_count: 1,
            latest_actor: actor.profile_id(),
            latest_event_at: now() - Duration::minutes(minutes_ago),
            read_at: None,
            target_post_id: None,
        })
    }

    pub fn service(&self) -> Service {
        Middleware::new(
            NotificationServiceServer::new(self.handler()),
            Arc::new(ResolveCaller::new(self.callers.clone())),
            Arc::new(|_: &_| {}),
        )
    }

    pub fn client(&self) -> NotificationServiceClient<Service> {
        NotificationServiceClient::new(self.service())
    }

    pub fn as_profile<T>(&self, actor: Actor, message: T) -> Request<T> {
        with_headers(
            message,
            &[
                ("x-user-id", actor.account),
                ("x-profile-id", actor.profile),
            ],
        )
    }

    pub fn as_account<T>(&self, account: &str, message: T) -> Request<T> {
        with_headers(message, &[("x-user-id", account)])
    }

    pub async fn subscribed(&self, actor: Actor) -> Vec<PushSubscription> {
        self.subscriptions
            .list_by_profile(actor.profile_id())
            .await
            .unwrap()
    }

    fn handler(&self) -> NotificationHandler {
        let clock = Arc::new(FixedClock::new(now()));
        let visible = Arc::new(ListVisibleProfileIds::new(self.profiles.clone()));
        let summarize = Arc::new(SummarizeProfiles::new(
            self.profiles.clone(),
            Arc::new(GetMediaFiles::new(
                self.media.clone(),
                self.storage.clone(),
                clock.clone(),
            )),
        ));
        let unread = Arc::new(GetUnreadCount::new(
            self.notifications.clone(),
            visible.clone(),
        ));
        NotificationHandler::new(
            ListNotifications::new(
                self.notifications.clone(),
                visible,
                summarize,
                unread.clone(),
            ),
            unread,
            MarkRead::new(self.notifications.clone(), clock.clone()),
            MarkAllRead::new(self.notifications.clone(), clock.clone()),
            Arc::new(GetPreferences::new(self.preferences.clone())),
            UpdatePreferences::new(self.preferences.clone(), clock.clone()),
            GetPushConfig::new(self.sender.clone()),
            RegisterPushSubscription::new(self.subscriptions.clone(), clock),
            UnregisterPushSubscription::new(self.subscriptions.clone()),
            GetPushSubscriptionStatus::new(self.subscriptions.clone()),
            ClaimPushEndpoint::new(self.subscriptions.clone()),
        )
    }
}
