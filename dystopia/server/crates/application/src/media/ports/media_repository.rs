use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq)]
pub struct NewMedia {
    pub id: MediaId,
    pub kind: MediaKind,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub key: MediaKey,
    pub thumbnail_key: Option<MediaKey>,
    pub uploader: ProfileId,
    pub owner: AccountId,
}

#[async_trait]
pub trait MediaRepository: Send + Sync {
    async fn find(&self, id: MediaId) -> Result<Option<Media>, PortError>;
    async fn find_many(&self, ids: &[MediaId]) -> Result<Vec<Media>, PortError>;
    async fn owned_ids(
        &self,
        uploader: ProfileId,
        ids: &[MediaId],
    ) -> Result<Vec<MediaId>, PortError>;
    async fn create(&self, new: NewMedia) -> Result<Media, PortError>;
    async fn delete(&self, id: MediaId) -> Result<(), PortError>;
}
