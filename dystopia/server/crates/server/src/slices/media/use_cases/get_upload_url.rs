use std::sync::Arc;

use uuid::Uuid;

use crate::slices::media::key::{extension_of, key_for, upload_content_type_allowed};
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
        if filename.is_empty() || !upload_content_type_allowed(content_type) {
            return Err(GetUploadUrlError::InvalidInput);
        }
        let media_id = Uuid::now_v7();
        let media_key = key_for(
            &profile_id.to_string(),
            &media_id.to_string(),
            &extension_of(filename),
        );
        let upload_url = self.storage.upload_url(&media_key, content_type).await?;
        Ok(UploadTarget {
            upload_url,
            media_key,
            media_id,
        })
    }
}
