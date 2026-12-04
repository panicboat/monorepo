use std::sync::Arc;

use application::media::use_cases::{
    DeleteMedia, DiscardDetachedMedia, GetMediaFiles, RegisterMedia, RegisterMediaInput,
    SelectOwnedMediaIds,
};
use application::profile::use_cases::ActingProfile;
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use testing::media::{FakeMediaRepository, FakeMediaStorage, FakeMediaUsage};
use testing::shared::FixedClock;

pub const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
pub const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
pub const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";

pub fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

pub fn key_for(profile: &str, media: &str, extension: &str) -> String {
    format!("media/{profile}/{media}{extension}")
}

pub fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

pub struct Fixture {
    pub storage: Arc<FakeMediaStorage>,
    pub repository: Arc<FakeMediaRepository>,
    pub usage: Arc<FakeMediaUsage>,
    pub profile: ProfileId,
    pub account: AccountId,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            storage: Arc::new(FakeMediaStorage::new()),
            repository: Arc::new(FakeMediaRepository::new()),
            usage: Arc::new(FakeMediaUsage::new()),
            profile: profile(PROFILE),
            account: AccountId::parse(ACCOUNT).unwrap(),
        }
    }

    pub fn register_media(&self) -> RegisterMedia {
        RegisterMedia::new(
            self.repository.clone(),
            self.storage.clone(),
            Arc::new(FixedClock::new(clock_time())),
        )
    }

    pub fn delete_media(&self) -> DeleteMedia {
        DeleteMedia::new(self.repository.clone(), self.storage.clone())
    }

    pub fn discard_detached_media(&self) -> DiscardDetachedMedia {
        DiscardDetachedMedia::new(
            self.repository.clone(),
            self.storage.clone(),
            self.usage.clone(),
        )
    }

    pub fn get_media_files(&self) -> GetMediaFiles {
        GetMediaFiles::new(
            self.repository.clone(),
            self.storage.clone(),
            Arc::new(FixedClock::new(clock_time())),
        )
    }

    pub fn select_owned_media_ids(&self) -> SelectOwnedMediaIds {
        SelectOwnedMediaIds::new(self.repository.clone())
    }

    pub fn input(&self, media_id: &str) -> RegisterMediaInput {
        RegisterMediaInput {
            acting: ActingProfile {
                account: self.account,
                account_text: ACCOUNT.to_string(),
                profile: self.profile,
            },
            media_id: media_id.to_string(),
            key: key_for(PROFILE, media_id, ".png"),
            kind: MediaKind::Image,
            filename: "a.png".to_string(),
            content_type: "image/png".to_string(),
            size_bytes: 10,
            thumbnail_key: None,
        }
    }

    pub fn nothing_is_tagged(&self) -> bool {
        self.storage.tagged.lock().unwrap().is_empty()
    }

    pub fn tags_of(&self, key: &str) -> Option<Vec<(String, String)>> {
        self.storage.tagged.lock().unwrap().get(key).cloned()
    }
}

pub fn legacy_media(id: MediaId, uploader: Option<ProfileId>) -> Media {
    Media {
        id,
        kind: MediaKind::Image,
        filename: None,
        content_type: None,
        size_bytes: None,
        key: MediaKey::stored(format!("media/image/{id}.png")),
        thumbnail_key: None,
        created_at: DateTime::<Utc>::UNIX_EPOCH,
        uploader,
        owner: None,
    }
}
