use std::sync::Arc;

use application::messaging::ports::{Message, MessagingRepository, Thread};
use application::messaging::use_cases::{
    CheckSendRestriction, GetOrCreateThread, GetThread, GetTotalUnreadCount, ListMessages,
    ListThreads, MarkRead, PresentThreads, SendMessage,
};
use application::notifications::ports::{PushSubscriptionRepository, Urgency};
use application::notifications::use_cases::{GetPreferences, SendPush};
use application::profile::ports::ProfileRecord;
use application::social::use_cases::{FollowsApproved, ListBlockedProfileIds};
use chrono::{DateTime, Duration, TimeZone, Utc};
use domain::messaging::values::{MessageId, ThreadId, ThreadPair};
use domain::notifications::policies::PushMessage;
use domain::profile::values::ProfileId;
use testing::messaging::FakeMessagingRepository;
use testing::notifications::{
    FakePreferenceRepository, FakePushSender, FakePushSubscriptionRepository,
};
use testing::shared::FixedClock;
use testing::social::{FakeBlockRepository, FakeFollowRepository};
use uuid::Uuid;

use crate::profile::support::Fixture as ProfileFixture;
pub use crate::profile::support::{account, profile, record};

pub const GUEST_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000e1";
pub const CAST_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000e2";
pub const OTHER_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000e3";
pub const GUEST: &str = "0190a000-0000-7000-8000-000000000051";
pub const CAST: &str = "0190a000-0000-7000-8000-000000000052";
pub const OTHER: &str = "0190a000-0000-7000-8000-000000000053";
pub const OUTSIDER: &str = "0190a000-0000-7000-8000-000000000054";
pub const UNKNOWN: &str = "0190a000-0000-7000-8000-000000000055";

const GUEST_ROLE: i32 = 1;
const CAST_ROLE: i32 = 2;

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 7, 9, 0, 0).unwrap()
}

pub fn endpoint(device: &str) -> String {
    format!("https://fcm.googleapis.com/fcm/send/{device}")
}

pub struct Fixture {
    pub profile: ProfileFixture,
    pub messaging: Arc<FakeMessagingRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
    pub subscriptions: Arc<FakePushSubscriptionRepository>,
    pub sender: Arc<FakePushSender>,
    clock: Arc<FixedClock>,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            profile: ProfileFixture::new(),
            messaging: Arc::new(FakeMessagingRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            follows: Arc::new(FakeFollowRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
            subscriptions: Arc::new(FakePushSubscriptionRepository::new()),
            sender: Arc::new(FakePushSender::new()),
            clock: Arc::new(FixedClock::new(now())),
        }
    }

    pub fn populated() -> Fixture {
        let fx = Fixture::new();
        fx.add_guest(GUEST_ACCOUNT, GUEST, "mika", "みか");
        fx.add_cast(CAST_ACCOUNT, CAST, "rin", "りん");
        fx.add_guest(OTHER_ACCOUNT, OTHER, "sora", "そら");
        fx.add_guest(OTHER_ACCOUNT, OUTSIDER, "kei", "けい");
        fx
    }

    pub fn add_guest(&self, owner: &str, id: &str, username: &str, display_name: &str) {
        self.add_profile(owner, id, GUEST_ROLE, username, display_name);
    }

    pub fn add_cast(&self, owner: &str, id: &str, username: &str, display_name: &str) {
        self.add_profile(owner, id, CAST_ROLE, username, display_name);
    }

    fn add_profile(&self, owner: &str, id: &str, role_code: i32, username: &str, name: &str) {
        self.profile.profiles.add(
            account(owner),
            ProfileRecord {
                username: Some(username.to_string()),
                display_name: Some(name.to_string()),
                role_code,
                ..record(id)
            },
        );
    }

    pub fn hide_profile(&self, id: &str) {
        self.profile.profiles.hide_profile(profile(id));
    }

    pub fn seed_thread(&self, one: &str, other: &str) -> Thread {
        self.seed_thread_as(ThreadId::generate(), one, other, None)
    }

    pub fn seed_thread_as(
        &self,
        id: ThreadId,
        one: &str,
        other: &str,
        last_message_at: Option<DateTime<Utc>>,
    ) -> Thread {
        let pair = ThreadPair::new(profile(one), profile(other));
        self.messaging.seed_thread(Thread {
            id,
            profile_a: Some(pair.profile_a()),
            profile_b: Some(pair.profile_b()),
            last_message_at,
            created_at: now(),
        })
    }

    pub fn seed_message(
        &self,
        thread: &Thread,
        sender: &str,
        content: &str,
        minutes_ago: i64,
    ) -> Message {
        self.seed_message_from(thread, Some(profile(sender)), content, minutes_ago)
    }

    pub fn seed_purged_message(&self, thread: &Thread, content: &str, minutes_ago: i64) -> Message {
        self.seed_message_from(thread, None, content, minutes_ago)
    }

    fn seed_message_from(
        &self,
        thread: &Thread,
        sender: Option<ProfileId>,
        content: &str,
        minutes_ago: i64,
    ) -> Message {
        self.messaging.seed_message(Message {
            id: MessageId::generate(),
            thread_id: thread.id,
            sender,
            content: content.to_string(),
            created_at: now() - Duration::minutes(minutes_ago),
        })
    }

    pub async fn threads_of(&self, id: &str) -> Vec<Thread> {
        self.messaging
            .list_threads(profile(id), None, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|listed| listed.item)
            .collect()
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

    pub fn follows_approved(&self) -> FollowsApproved {
        FollowsApproved::new(self.follows.clone())
    }

    pub fn check_send_restriction(&self) -> CheckSendRestriction {
        CheckSendRestriction::new(
            Arc::new(ListBlockedProfileIds::new(self.blocks.clone())),
            Arc::new(self.profile.get_visible_role()),
            Arc::new(self.follows_approved()),
        )
    }

    pub fn present_threads(&self) -> PresentThreads {
        PresentThreads::new(
            self.messaging.clone(),
            Arc::new(self.profile.summarize_profiles()),
        )
    }

    pub fn get_total_unread_count(&self) -> GetTotalUnreadCount {
        GetTotalUnreadCount::new(
            self.messaging.clone(),
            Arc::new(self.profile.list_visible_profile_ids()),
        )
    }

    pub fn send_push(&self) -> SendPush {
        SendPush::new(
            Some(self.sender.clone()),
            Arc::new(GetPreferences::new(self.preferences.clone())),
            Arc::new(self.profile.get_visible_profile()),
            Arc::new(self.profile.list_account_visible_profile_ids()),
            self.subscriptions.clone(),
        )
    }

    pub fn send_message(&self) -> SendMessage {
        SendMessage::new(
            self.messaging.clone(),
            Arc::new(self.profile.get_visible_profile()),
            Arc::new(self.check_send_restriction()),
            Arc::new(self.send_push()),
            self.clock.clone(),
        )
    }

    pub fn list_threads(&self) -> ListThreads {
        ListThreads::new(
            self.messaging.clone(),
            Arc::new(self.present_threads()),
            Arc::new(self.get_total_unread_count()),
        )
    }

    pub fn get_or_create_thread(&self) -> GetOrCreateThread {
        GetOrCreateThread::new(
            self.messaging.clone(),
            Arc::new(self.profile.get_visible_profile()),
            Arc::new(self.check_send_restriction()),
            Arc::new(self.present_threads()),
            self.clock.clone(),
        )
    }

    pub fn get_thread(&self) -> GetThread {
        GetThread::new(
            self.messaging.clone(),
            Arc::new(self.present_threads()),
            Arc::new(self.check_send_restriction()),
        )
    }

    pub fn list_messages(&self) -> ListMessages {
        ListMessages::new(
            self.messaging.clone(),
            Arc::new(self.profile.get_visible_profile()),
        )
    }

    pub fn mark_read(&self) -> MarkRead {
        MarkRead::new(self.messaging.clone(), self.clock.clone())
    }
}

pub fn thread_id(number: u8) -> ThreadId {
    ThreadId::new(
        Uuid::parse_str(&format!("0190a000-0000-7000-8000-0000000002{number:02x}")).unwrap(),
    )
}
