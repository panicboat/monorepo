use std::sync::Arc;

use domain::media::values::{MediaId, MediaKey, UploadContentType};
use domain::profile::values::ProfileId;
use uuid::Uuid;

use crate::slices::media::storage::{Storage, StorageError};

#[derive(Debug)]
pub struct UploadTarget {
    pub upload_url: String,
    pub media_key: String,
    pub media_id: Uuid,
}

#[derive(Debug, thiserror::Error)]
pub enum GetUploadUrlError {
    #[error("the filename or content type is not accepted")]
    InvalidInput,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

pub struct GetUploadUrl {
    storage: Arc<dyn Storage>,
}

impl GetUploadUrl {
    pub fn new(storage: Arc<dyn Storage>) -> GetUploadUrl {
        GetUploadUrl { storage }
    }

    pub async fn call(
        &self,
        filename: &str,
        content_type: &str,
        profile_id: Uuid,
    ) -> Result<UploadTarget, GetUploadUrlError> {
        if filename.is_empty() || UploadContentType::parse(content_type).is_none() {
            return Err(GetUploadUrlError::InvalidInput);
        }
        let media_id = MediaId::generate();
        let media_key = MediaKey::issue(ProfileId::new(profile_id), media_id, filename);
        let upload_url = self
            .storage
            .upload_url(media_key.as_str(), content_type)
            .await?;
        Ok(UploadTarget {
            upload_url,
            media_key: media_key.as_str().to_string(),
            media_id: media_id.as_uuid(),
        })
    }
}
