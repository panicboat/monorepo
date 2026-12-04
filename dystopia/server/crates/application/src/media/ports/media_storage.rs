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

    async fn delete_all(&self, keys: &[&MediaKey]) -> Result<bool, PortError> {
        // A refused delete does not short-circuit: every key is tried, so it does not strand the other file.
        let mut all_deleted = true;
        for key in keys {
            all_deleted &= self.delete(key).await?;
        }
        Ok(all_deleted)
    }
}
