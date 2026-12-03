use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

pub struct ListVisibleProfileIds {
    repository: Arc<dyn ProfileRepository>,
}

impl ListVisibleProfileIds {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> ListVisibleProfileIds {
        ListVisibleProfileIds { repository }
    }

    pub async fn call(&self, ids: &[ProfileId]) -> Result<HashSet<ProfileId>, PortError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        Ok(self
            .repository
            .visible_ids(ids)
            .await?
            .into_iter()
            .collect())
    }
}
