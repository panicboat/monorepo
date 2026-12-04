use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

pub struct ListLockedProfileIds {
    repository: Arc<dyn ProfileRepository>,
}

impl ListLockedProfileIds {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> ListLockedProfileIds {
        ListLockedProfileIds { repository }
    }

    pub async fn call(&self, ids: &[ProfileId]) -> Result<HashSet<ProfileId>, PortError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        Ok(self
            .repository
            .visible_locked_ids(ids)
            .await?
            .into_iter()
            .collect())
    }
}
