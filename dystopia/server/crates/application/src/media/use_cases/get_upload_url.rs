use std::sync::Arc;

use domain::media::values::{MediaId, MediaKey, UploadContentType};
use domain::profile::values::ProfileId;

use crate::media::ports::MediaStorage;
use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq)]
pub struct IssuedUpload {
    pub url: String,
    pub key: MediaKey,
    pub id: MediaId,
}

#[derive(Debug, thiserror::Error)]
pub enum GetUploadUrlError {
    #[error("the filename or content type is not accepted")]
    InvalidInput,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetUploadUrl {
    storage: Arc<dyn MediaStorage>,
}

impl GetUploadUrl {
    pub fn new(storage: Arc<dyn MediaStorage>) -> GetUploadUrl {
        GetUploadUrl { storage }
    }

    pub async fn call(
        &self,
        filename: &str,
        content_type: &str,
        profile: ProfileId,
    ) -> Result<IssuedUpload, GetUploadUrlError> {
        let content_type = UploadContentType::parse(content_type)
            .filter(|_| !filename.is_empty())
            .ok_or(GetUploadUrlError::InvalidInput)?;
        let id = MediaId::generate();
        let key = MediaKey::issue(profile, id, filename);
        let url = self.storage.upload_url(&key, &content_type).await?;
        Ok(IssuedUpload { url, key, id })
    }
}
