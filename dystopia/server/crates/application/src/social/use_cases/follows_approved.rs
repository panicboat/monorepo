use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::shared::PortError;
use crate::social::ports::FollowRepository;

pub struct FollowsApproved {
    repository: Arc<dyn FollowRepository>,
}

impl FollowsApproved {
    pub fn new(repository: Arc<dyn FollowRepository>) -> FollowsApproved {
        FollowsApproved { repository }
    }

    pub async fn call(&self, follower: ProfileId, followee: ProfileId) -> Result<bool, PortError> {
        Ok(self
            .repository
            .approved_followees(follower, &[followee])
            .await?
            .contains(&followee))
    }
}
