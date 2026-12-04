use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::shared::PortError;
use crate::social::ports::BlockRepository;

pub struct ListBlockedProfileIds {
    repository: Arc<dyn BlockRepository>,
}

impl ListBlockedProfileIds {
    pub fn new(repository: Arc<dyn BlockRepository>) -> ListBlockedProfileIds {
        ListBlockedProfileIds { repository }
    }

    pub async fn call(&self, viewer: ProfileId) -> Result<HashSet<ProfileId>, PortError> {
        Ok(self
            .repository
            .blocked_either_way(viewer)
            .await?
            .into_iter()
            .collect())
    }
}
