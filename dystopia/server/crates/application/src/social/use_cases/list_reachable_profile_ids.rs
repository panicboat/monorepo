use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::use_cases::ListVisibleProfileIds;
use crate::shared::PortError;
use crate::social::use_cases::ListBlockedProfileIds;

pub struct ListReachableProfileIds {
    visible: Arc<ListVisibleProfileIds>,
    blocked: Arc<ListBlockedProfileIds>,
}

impl ListReachableProfileIds {
    pub fn new(
        visible: Arc<ListVisibleProfileIds>,
        blocked: Arc<ListBlockedProfileIds>,
    ) -> ListReachableProfileIds {
        ListReachableProfileIds { visible, blocked }
    }

    pub async fn call(
        &self,
        viewer: ProfileId,
        ids: &[ProfileId],
    ) -> Result<HashSet<ProfileId>, PortError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        let visible = self.visible.call(ids).await?;
        let blocked = self.blocked.call(viewer).await?;
        Ok(ids
            .iter()
            .copied()
            .filter(|id| *id == viewer || (visible.contains(id) && !blocked.contains(id)))
            .collect())
    }
}
