use std::sync::Arc;

use application::media::use_cases::GetMediaFiles;
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    GetVisibleProfile, GetVisibleRole, ListAccountVisibleProfileIds, ListLockedProfileIds,
    ListVisibleProfileIds, SameAccount, SummarizeProfiles,
};
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::profile::FakeProfileRepository;
use testing::shared::FixedClock;

pub const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";
pub const OTHER_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c2";
pub const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
pub const SECOND_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
pub const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000003";
pub const UNKNOWN_PROFILE: &str = "0190a000-0000-7000-8000-000000000004";

pub fn account(value: &str) -> AccountId {
    AccountId::parse(value).unwrap()
}

pub fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

pub fn record(id: &str) -> ProfileRecord {
    ProfileRecord {
        id: profile(id),
        username: None,
        display_name: None,
        avatar_media_id: None,
        is_private: false,
        role_code: 1,
        industry: None,
    }
}

fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

pub fn stored_media(id: MediaId) -> Media {
    Media {
        id,
        kind: MediaKind::Image,
        filename: None,
        content_type: None,
        size_bytes: None,
        key: MediaKey::stored(format!("media/image/{id}.png")),
        thumbnail_key: None,
        created_at: DateTime::<Utc>::UNIX_EPOCH,
        uploader: None,
        owner: None,
    }
}

pub struct Fixture {
    pub profiles: Arc<FakeProfileRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            profiles: Arc::new(FakeProfileRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
        }
    }

    pub fn list_visible_profile_ids(&self) -> ListVisibleProfileIds {
        ListVisibleProfileIds::new(self.profiles.clone())
    }

    pub fn get_visible_profile(&self) -> GetVisibleProfile {
        GetVisibleProfile::new(self.profiles.clone())
    }

    pub fn list_account_visible_profile_ids(&self) -> ListAccountVisibleProfileIds {
        ListAccountVisibleProfileIds::new(self.profiles.clone())
    }

    pub fn get_visible_role(&self) -> GetVisibleRole {
        GetVisibleRole::new(self.profiles.clone())
    }

    pub fn same_account(&self) -> SameAccount {
        SameAccount::new(self.profiles.clone())
    }

    pub fn list_locked_profile_ids(&self) -> ListLockedProfileIds {
        ListLockedProfileIds::new(self.profiles.clone())
    }

    pub fn summarize_profiles(&self) -> SummarizeProfiles {
        let media_files = GetMediaFiles::new(
            self.media.clone(),
            self.storage.clone(),
            Arc::new(FixedClock::new(clock_time())),
        );
        SummarizeProfiles::new(self.profiles.clone(), Arc::new(media_files))
    }
}
