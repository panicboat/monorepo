use std::sync::Arc;

use application::media::use_cases::GetMediaFiles;
use application::messaging::use_cases::{
    CheckSendRestriction, GetOrCreateThread, GetThread, GetTotalUnreadCount, ListMessages,
    ListThreads, MarkRead, PresentThreads, SendMessage,
};
use application::notifications::use_cases::{GetPreferences, SendPush};
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    GetVisibleProfile, GetVisibleRole, ListAccountVisibleProfileIds, ListVisibleProfileIds,
    ResolveCaller, SummarizeProfiles,
};
use application::social::use_cases::{FollowsApproved, ListBlockedProfileIds};
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use presentation::grpc::messaging::handlers::MessagingHandler;
use presentation::grpc::shared::Middleware;
use presentation::grpc::stub::messaging::v1::messaging_service_client::MessagingServiceClient;
use presentation::grpc::stub::messaging::v1::messaging_service_server::MessagingServiceServer;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::messaging::FakeMessagingRepository;
use testing::notifications::{
    FakePreferenceRepository, FakePushSender, FakePushSubscriptionRepository,
};
use testing::profile::{FakeCallerProfiles, FakeProfileRepository};
use testing::shared::FixedClock;
use testing::social::{FakeBlockRepository, FakeFollowRepository};
use tonic::Request;

use crate::support::with_headers;

pub type Service = Middleware<MessagingServiceServer<MessagingHandler>>;

#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub account: &'static str,
    pub profile: &'static str,
    role_code: i32,
    is_private: bool,
}

pub const CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000f1",
    profile: "0190a000-0000-7000-8000-000000000071",
    role_code: 2,
    is_private: false,
};
pub const GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000f2",
    profile: "0190a000-0000-7000-8000-000000000072",
    role_code: 1,
    is_private: false,
};
pub const OUTSIDER: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000f3",
    profile: "0190a000-0000-7000-8000-000000000073",
    role_code: 1,
    is_private: false,
};
pub const PRIVATE_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000f4",
    profile: "0190a000-0000-7000-8000-000000000074",
    role_code: 2,
    is_private: true,
};
pub const UNKNOWN_PROFILE: &str = "0190a000-0000-7000-8000-000000000079";
pub const UNKNOWN_THREAD: &str = "0190a000-0000-7000-8000-0000000002ff";
pub const UNKNOWN_MESSAGE: &str = "0190a000-0000-7000-8000-0000000003ff";

const ACTORS: [Actor; 4] = [CAST, GUEST, OUTSIDER, PRIVATE_CAST];

impl Actor {
    pub fn account_id(&self) -> AccountId {
        AccountId::parse(self.account).unwrap()
    }

    pub fn profile_id(&self) -> ProfileId {
        ProfileId::parse(self.profile).unwrap()
    }
}

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 7, 9, 0, 0).unwrap()
}

pub struct MessagingHarness {
    pub callers: Arc<FakeCallerProfiles>,
    pub profiles: Arc<FakeProfileRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub messaging: Arc<FakeMessagingRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
    pub subscriptions: Arc<FakePushSubscriptionRepository>,
    pub sender: Arc<FakePushSender>,
}

impl MessagingHarness {
    pub fn new() -> MessagingHarness {
        let harness = MessagingHarness {
            callers: Arc::new(FakeCallerProfiles::new()),
            profiles: Arc::new(FakeProfileRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
            messaging: Arc::new(FakeMessagingRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            follows: Arc::new(FakeFollowRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
            subscriptions: Arc::new(FakePushSubscriptionRepository::new()),
            sender: Arc::new(FakePushSender::new()),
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
                    is_private: actor.is_private,
                    role_code: actor.role_code,
                    industry: None,
                },
            );
        }
        harness
    }

    pub fn service(&self) -> Service {
        Middleware::new(
            MessagingServiceServer::new(self.handler()),
            Arc::new(ResolveCaller::new(self.callers.clone())),
            Arc::new(|_: &_| {}),
        )
    }

    pub fn client(&self) -> MessagingServiceClient<Service> {
        MessagingServiceClient::new(self.service())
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

    fn handler(&self) -> MessagingHandler {
        let clock = Arc::new(FixedClock::new(now()));
        let visible = Arc::new(ListVisibleProfileIds::new(self.profiles.clone()));
        let get_profile = Arc::new(GetVisibleProfile::new(self.profiles.clone()));
        let summarize = Arc::new(SummarizeProfiles::new(
            self.profiles.clone(),
            Arc::new(GetMediaFiles::new(
                self.media.clone(),
                self.storage.clone(),
                clock.clone(),
            )),
        ));
        let restriction = Arc::new(CheckSendRestriction::new(
            Arc::new(ListBlockedProfileIds::new(self.blocks.clone())),
            Arc::new(GetVisibleRole::new(self.profiles.clone())),
            Arc::new(FollowsApproved::new(self.follows.clone())),
        ));
        let present = Arc::new(PresentThreads::new(
            self.messaging.clone(),
            summarize.clone(),
        ));
        let total_unread = Arc::new(GetTotalUnreadCount::new(
            self.messaging.clone(),
            visible.clone(),
        ));
        let push = Arc::new(SendPush::new(
            Some(self.sender.clone()),
            Arc::new(GetPreferences::new(self.preferences.clone())),
            get_profile.clone(),
            Arc::new(ListAccountVisibleProfileIds::new(self.profiles.clone())),
            self.subscriptions.clone(),
        ));
        MessagingHandler::new(
            SendMessage::new(
                self.messaging.clone(),
                get_profile.clone(),
                restriction.clone(),
                push,
                clock.clone(),
            ),
            ListThreads::new(
                self.messaging.clone(),
                present.clone(),
                total_unread.clone(),
            ),
            GetOrCreateThread::new(
                self.messaging.clone(),
                get_profile.clone(),
                restriction.clone(),
                present.clone(),
                clock.clone(),
            ),
            GetThread::new(self.messaging.clone(), present, restriction),
            ListMessages::new(self.messaging.clone(), get_profile),
            MarkRead::new(self.messaging.clone(), clock),
            total_unread,
        )
    }
}
