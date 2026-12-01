use std::sync::Arc;

use domain::media::values::{MediaId, MediaKey};
use domain::profile::values::ProfileId;
use uuid::Uuid;

use crate::slices::media::repository::{MediaRepository, MediaRow, NewMedia};
use crate::slices::media::storage::{Storage, StorageError};

const OWNER_TAG: &str = "owner-account-id";

#[derive(Debug, Clone)]
pub struct RegisterMediaInput {
    pub profile_id: Uuid,
    pub account_id: String,
    pub media_id: String,
    pub media_key: String,
    pub media_type: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub thumbnail_key: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterMediaError {
    #[error("the media id or a key was not issued to the profile")]
    KeyNotIssued,
    #[error("the file has not been uploaded")]
    UploadMissing,
    #[error("the owner account id is not a UUID: {0}")]
    InvalidOwner(uuid::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub struct RegisterMedia {
    repo: MediaRepository,
    storage: Arc<dyn Storage>,
}

impl RegisterMedia {
    pub fn new(repo: MediaRepository, storage: Arc<dyn Storage>) -> RegisterMedia {
        RegisterMedia { repo, storage }
    }

    pub async fn call(&self, input: RegisterMediaInput) -> Result<MediaRow, RegisterMediaError> {
        let profile = ProfileId::new(input.profile_id);
        let media_id = MediaId::parse(&input.media_id)
            .filter(|_| MediaKey::issued_to(&input.media_key, profile, &input.media_id).is_some())
            .ok_or(RegisterMediaError::KeyNotIssued)?
            .as_uuid();
        if input
            .thumbnail_key
            .as_deref()
            .is_some_and(|key| MediaKey::owned_by(key, profile).is_none())
        {
            return Err(RegisterMediaError::KeyNotIssued);
        }
        let owner_account_id =
            Uuid::parse_str(&input.account_id).map_err(RegisterMediaError::InvalidOwner)?;
        // Tag before the row exists: an object that cannot be tagged was never uploaded.
        if !self
            .storage
            .tag(&input.media_key, &[(OWNER_TAG, &input.account_id)])
            .await?
        {
            return Err(RegisterMediaError::UploadMissing);
        }
        let row = self
            .repo
            .create(&NewMedia {
                id: media_id,
                media_type: input.media_type,
                filename: input.filename,
                content_type: input.content_type,
                size_bytes: input.size_bytes,
                media_key: input.media_key,
                thumbnail_key: input.thumbnail_key,
                uploader_profile_id: input.profile_id,
                owner_account_id,
            })
            .await?;
        Ok(row)
    }
}
