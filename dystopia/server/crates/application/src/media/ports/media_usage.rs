use async_trait::async_trait;
use domain::media::values::MediaId;

use crate::shared::PortError;

#[async_trait]
pub trait MediaUsage: Send + Sync {
    async fn in_use(&self, ids: &[MediaId]) -> Result<Vec<MediaId>, PortError>;
}
