use std::sync::Arc;

use chrono::{DateTime, Utc};
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};

use crate::media::ports::{MediaRepository, MediaStorage, NewMedia};
use crate::profile::use_cases::ActingProfile;
use crate::shared::{Clock, PortError};

const OWNER_TAG: &str = "owner-account-id";

#[derive(Debug, Clone)]
pub struct RegisterMediaInput {
    pub acting: ActingProfile,
    pub media_id: String,
    pub key: String,
    pub kind: MediaKind,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub thumbnail_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaView {
    pub media: Media,
    pub url: String,
    pub thumbnail_url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterMediaError {
    #[error("the media id or a key was not issued to the profile")]
    KeyNotIssued,
    #[error("the file has not been uploaded")]
    UploadMissing,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct RegisterMedia {
    repository: Arc<dyn MediaRepository>,
    storage: Arc<dyn MediaStorage>,
    clock: Arc<dyn Clock>,
}

impl RegisterMedia {
    pub fn new(
        repository: Arc<dyn MediaRepository>,
        storage: Arc<dyn MediaStorage>,
        clock: Arc<dyn Clock>,
    ) -> RegisterMedia {
        RegisterMedia {
            repository,
            storage,
            clock,
        }
    }

    pub async fn call(&self, input: RegisterMediaInput) -> Result<MediaView, RegisterMediaError> {
        let profile = input.acting.profile;
        let (Some(id), Some(key)) = (
            MediaId::parse(&input.media_id),
            MediaKey::issued_to(&input.key, profile, &input.media_id),
        ) else {
            return Err(RegisterMediaError::KeyNotIssued);
        };
        let thumbnail_key = input
            .thumbnail_key
            .as_deref()
            .map(|raw| MediaKey::owned_by(raw, profile).ok_or(RegisterMediaError::KeyNotIssued))
            .transpose()?;
        // Tag before the row exists: an object that cannot be tagged was never uploaded.
        if !self
            .storage
            .tag(&key, &[(OWNER_TAG, &input.acting.account_text)])
            .await?
        {
            return Err(RegisterMediaError::UploadMissing);
        }
        let media = self
            .repository
            .create(NewMedia {
                id,
                kind: input.kind,
                filename: input.filename,
                content_type: input.content_type,
                size_bytes: input.size_bytes,
                key,
                thumbnail_key,
                uploader: profile,
                owner: input.acting.account,
            })
            .await?;
        Ok(self.view_of(media).await?)
    }

    async fn view_of(&self, media: Media) -> Result<MediaView, PortError> {
        let now = self.clock.now();
        let url = self.download_url(media.key.as_ref(), now).await?;
        let thumbnail_url = self.download_url(media.thumbnail_key.as_ref(), now).await?;
        Ok(MediaView {
            media,
            url,
            thumbnail_url,
        })
    }

    async fn download_url(
        &self,
        key: Option<&MediaKey>,
        now: DateTime<Utc>,
    ) -> Result<String, PortError> {
        match key {
            Some(key) => self.storage.download_url(key, now).await,
            None => Ok(String::new()),
        }
    }
}
