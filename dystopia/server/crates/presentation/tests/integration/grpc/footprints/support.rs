use std::sync::Arc;

use application::footprints::use_cases::{GetUnreadCount, ListFootprints, MarkRead, RecordVisit};
use application::media::use_cases::GetMediaFiles;
use application::notifications::use_cases::GetPreferences;
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    GetVisibleProfile, ListVisibleProfileIds, ResolveCaller, SummarizeProfiles,
};
use application::social::use_cases::ListBlockedProfileIds;
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use presentation::grpc::footprints::handlers::FootprintsHandler;
use presentation::grpc::shared::Middleware;
use presentation::grpc::stub::footprints::v1::footprints_service_client::FootprintsServiceClient;
use presentation::grpc::stub::footprints::v1::footprints_service_server::FootprintsServiceServer;
use testing::footprints::FakeFootprintsRepository;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::notifications::FakePreferenceRepository;
use testing::profile::{FakeCallerProfiles, FakeProfileRepository};
use testing::shared::FixedClock;
use testing::social::FakeBlockRepository;
use tonic::Request;

use crate::support::with_headers;

pub type Service = Middleware<FootprintsServiceServer<FootprintsHandler>>;

#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub account: &'static str,
    pub profile: &'static str,
    role_code: i32,
    is_private: bool,
}

pub const CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d1",
    profile: "0190a000-0000-7000-8000-000000000091",
    role_code: 2,
    is_private: false,
};
pub const OTHER_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d2",
    profile: "0190a000-0000-7000-8000-000000000092",
    role_code: 2,
    is_private: false,
};
pub const GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d3",
    profile: "0190a000-0000-7000-8000-000000000093",
    role_code: 1,
    is_private: false,
};
pub const PRIVATE_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d4",
    profile: "0190a000-0000-7000-8000-000000000094",
    role_code: 1,
    is_private: true,
};

const ACTORS: [Actor; 4] = [CAST, OTHER_CAST, GUEST, PRIVATE_GUEST];

impl Actor {
    pub fn account_id(&self) -> AccountId {
        AccountId::parse(self.account).unwrap()
    }

    pub fn profile_id(&self) -> ProfileId {
        ProfileId::parse(self.profile).unwrap()
    }
}

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 9, 9, 0, 0).unwrap()
}

pub struct FootprintsHarness {
    pub callers: Arc<FakeCallerProfiles>,
    pub profiles: Arc<FakeProfileRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub footprints: Arc<FakeFootprintsRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
}

impl FootprintsHarness {
    pub fn new() -> FootprintsHarness {
        let harness = FootprintsHarness {
            callers: Arc::new(FakeCallerProfiles::new()),
            profiles: Arc::new(FakeProfileRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
            footprints: Arc::new(FakeFootprintsRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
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
            FootprintsServiceServer::new(self.handler()),
            Arc::new(ResolveCaller::new(self.callers.clone())),
            Arc::new(|_: &_| {}),
        )
    }

    pub fn client(&self) -> FootprintsServiceClient<Service> {
        FootprintsServiceClient::new(self.service())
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

    fn handler(&self) -> FootprintsHandler {
        let clock = Arc::new(FixedClock::new(now()));
        let visible = Arc::new(ListVisibleProfileIds::new(self.profiles.clone()));
        let blocked = Arc::new(ListBlockedProfileIds::new(self.blocks.clone()));
        let summarize = Arc::new(SummarizeProfiles::new(
            self.profiles.clone(),
            Arc::new(GetMediaFiles::new(
                self.media.clone(),
                self.storage.clone(),
                clock.clone(),
            )),
        ));
        FootprintsHandler::new(
            RecordVisit::new(
                self.footprints.clone(),
                blocked.clone(),
                Arc::new(GetPreferences::new(self.preferences.clone())),
                Arc::new(GetVisibleProfile::new(self.profiles.clone())),
                clock.clone(),
            ),
            ListFootprints::new(
                self.footprints.clone(),
                blocked.clone(),
                visible.clone(),
                summarize,
            ),
            GetUnreadCount::new(self.footprints.clone(), visible, blocked),
            MarkRead::new(self.footprints.clone(), clock),
        )
    }
}
