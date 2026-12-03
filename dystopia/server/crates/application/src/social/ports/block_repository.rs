use async_trait::async_trait;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[async_trait]
pub trait BlockRepository: Send + Sync {
    async fn blocked_either_way(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError>;
}
