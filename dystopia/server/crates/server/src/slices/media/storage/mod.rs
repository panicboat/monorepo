pub mod config;
pub mod local;
pub mod s3;

use std::time::SystemTime;

use async_trait::async_trait;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("failed to presign the request: {0}")]
    Presign(String),
    #[error("the storage request failed: {0}")]
    Request(String),
}

#[async_trait]
pub trait Storage: Send + Sync {
    async fn upload_url(&self, key: &str, content_type: &str) -> Result<String, StorageError>;
    async fn download_url(&self, key: &str, now: SystemTime) -> Result<String, StorageError>;
    async fn delete(&self, key: &str) -> Result<bool, StorageError>;
    async fn tag(&self, key: &str, tags: &[(&str, &str)]) -> Result<bool, StorageError>;
}
