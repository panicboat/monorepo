use std::sync::Arc;

use application::notifications::ports::{
    Notification, PushSender, PushSubscriptionRepository, Urgency,
};
use application::notifications::use_cases::{
    ClaimPushEndpoint, GetPreferences, GetPushConfig, GetPushSubscriptionStatus, GetUnreadCount,
    ListNotifications, MarkAllRead, MarkRead, RegisterPushSubscription, SendPush, SendPushInput,
    UnregisterPushSubscription, UpdatePreferences,
};
use application::profile::ports::ProfileRecord;
use chrono::{DateTime, Duration, TimeZone, Utc};
use domain::notifications::policies::PushMessage;
use domain::notifications::values::{NotificationId, NotificationType};
use testing::notifications::{
    FakeNotificationRepository, FakePreferenceRepository, FakePushSender,
    FakePushSubscriptionRepository,
};
use testing::shared::FixedClock;
use uuid::Uuid;

use crate::profile::support::Fixture as ProfileFixture;
pub use crate::profile::support::{account, profile, record};

pub const RECIPIENT_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000d1";
pub const ACTOR_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000d2";
pub const RECIPIENT: &str = "0190a000-0000-7000-8000-000000000041";
pub const SIBLING: &str = "0190a000-0000-7000-8000-000000000042";
pub const ACTOR: &str = "0190a000-0000-7000-8000-000000000043";
pub const SECOND_ACTOR: &str = "0190a000-0000-7000-8000-000000000044";
pub const POST: &str = "0190a000-0000-7000-8000-0000000000f1";

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap()
}

pub fn endpoint(device: &str) -> String {
    format!("https://fcm.googleapis.com/fcm/send/{device}")
}

pub struct Fixture {
    pub profile: ProfileFixture,
    pub notifications: Arc<FakeNotificationRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
    pub subscriptions: Arc<FakePushSubscriptionRepository>,
    pub sender: Arc<FakePushSender>,
    clock: Arc<FixedClock>,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            profile: ProfileFixture::new(),
            notifications: Arc::new(FakeNotificationRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
            subscriptions: Arc::new(FakePushSubscriptionRepository::new()),
            sender: Arc::new(FakePushSender::new()),
            clock: Arc::new(FixedClock::new(now())),
        }
    }

    pub fn add_profile(&self, owner: &str, id: &str, username: &str, display_name: &str) {
        self.profile.profiles.add(
            account(owner),
            ProfileRecord {
                username: Some(username.to_string()),
                display_name: Some(display_name.to_string()),
                ..record(id)
            },
        );
    }

    pub fn hide_profile(&self, id: &str) {
        self.profile.profiles.hide_profile(profile(id));
    }

    pub fn notify(&self, actor: &str, minutes_ago: i64) -> Notification {
        self.notifications.insert(Notification {
            id: NotificationId::new(Uuid::now_v7()),
            recipient: profile(RECIPIENT),
            kind: NotificationType::Like,
            target_resource_id: Uuid::now_v7().to_string(),
            actor_count: 1,
            latest_actor: profile(actor),
            latest_event_at: now() - Duration::minutes(minutes_ago),
            read_at: None,
            target_post_id: None,
        })
    }

    pub async fn subscribe(&self, owner: &str, id: &str, device: &str) {
        self.subscriptions
            .upsert(
                account(owner),
                profile(id),
                &endpoint(device),
                "BKey",
                "auth",
                now(),
            )
            .await
            .unwrap();
    }

    pub async fn subscribed_endpoints(&self, id: &str) -> Vec<String> {
        self.subscriptions
            .list_by_profile(profile(id))
            .await
            .unwrap()
            .into_iter()
            .map(|subscription| subscription.endpoint)
            .collect()
    }

    pub fn sent(&self) -> Vec<(String, PushMessage, Urgency)> {
        self.sender
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|(delivery, urgency)| {
                (
                    delivery.target.endpoint.clone(),
                    delivery.message.clone(),
                    *urgency,
                )
            })
            .collect()
    }

    pub fn get_unread_count(&self) -> GetUnreadCount {
        GetUnreadCount::new(
            self.notifications.clone(),
            Arc::new(self.profile.list_visible_profile_ids()),
        )
    }

    pub fn list_notifications(&self) -> ListNotifications {
        ListNotifications::new(
            self.notifications.clone(),
            Arc::new(self.profile.list_visible_profile_ids()),
            Arc::new(self.profile.summarize_profiles()),
            Arc::new(self.get_unread_count()),
        )
    }

    pub fn mark_read(&self) -> MarkRead {
        MarkRead::new(self.notifications.clone(), self.clock.clone())
    }

    pub fn mark_all_read(&self) -> MarkAllRead {
        MarkAllRead::new(self.notifications.clone(), self.clock.clone())
    }

    pub fn get_preferences(&self) -> GetPreferences {
        GetPreferences::new(self.preferences.clone())
    }

    pub fn update_preferences(&self) -> UpdatePreferences {
        UpdatePreferences::new(self.preferences.clone(), self.clock.clone())
    }

    pub fn get_push_config(&self, sender: Option<Arc<dyn PushSender>>) -> GetPushConfig {
        GetPushConfig::new(sender)
    }

    pub fn register_push_subscription(&self) -> RegisterPushSubscription {
        RegisterPushSubscription::new(self.subscriptions.clone(), self.clock.clone())
    }

    pub fn unregister_push_subscription(&self) -> UnregisterPushSubscription {
        UnregisterPushSubscription::new(self.subscriptions.clone())
    }

    pub fn get_push_subscription_status(&self) -> GetPushSubscriptionStatus {
        GetPushSubscriptionStatus::new(self.subscriptions.clone())
    }

    pub fn claim_push_endpoint(&self) -> ClaimPushEndpoint {
        ClaimPushEndpoint::new(self.subscriptions.clone())
    }

    pub fn send_push_with(&self, sender: Option<Arc<dyn PushSender>>) -> SendPush {
        SendPush::new(
            sender,
            Arc::new(self.get_preferences()),
            Arc::new(self.profile.get_visible_profile()),
            Arc::new(self.profile.list_account_visible_profile_ids()),
            self.subscriptions.clone(),
        )
    }

    pub fn send_push(&self) -> SendPush {
        self.send_push_with(Some(self.sender.clone()))
    }
}

pub fn input(kind: NotificationType) -> SendPushInput {
    SendPushInput {
        recipient: profile(RECIPIENT),
        kind,
        actor: profile(ACTOR),
        post_id: Some(POST.to_string()),
        thread_id: None,
        excerpt: None,
    }
}
