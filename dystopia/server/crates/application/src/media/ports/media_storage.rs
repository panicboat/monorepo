use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::media::values::{MediaKey, UploadContentType};

use crate::shared::PortError;

#[async_trait]
pub trait MediaStorage: Send + Sync {
    async fn upload_url(
        &self,
        key: &MediaKey,
        content_type: &UploadContentType,
    ) -> Result<String, PortError>;
    async fn download_url(&self, key: &MediaKey, now: DateTime<Utc>) -> Result<String, PortError>;
    async fn delete(&self, key: &MediaKey) -> Result<bool, PortError>;
    async fn tag(&self, key: &MediaKey, tags: &[(&str, &str)]) -> Result<bool, PortError>;
}
