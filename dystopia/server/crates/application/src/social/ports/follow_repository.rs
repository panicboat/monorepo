use async_trait::async_trait;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[async_trait]
pub trait FollowRepository: Send + Sync {
    async fn approved_followees(
        &self,
        follower: ProfileId,
        followees: &[ProfileId],
    ) -> Result<Vec<ProfileId>, PortError>;
}
