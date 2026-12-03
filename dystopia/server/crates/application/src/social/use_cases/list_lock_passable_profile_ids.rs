use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::use_cases::ListLockedProfileIds;
use crate::shared::PortError;
use crate::social::ports::FollowRepository;

pub struct ListLockPassableProfileIds {
    locked: Arc<ListLockedProfileIds>,
    follows: Arc<dyn FollowRepository>,
}

impl ListLockPassableProfileIds {
    pub fn new(
        locked: Arc<ListLockedProfileIds>,
        follows: Arc<dyn FollowRepository>,
    ) -> ListLockPassableProfileIds {
        ListLockPassableProfileIds { locked, follows }
    }

    pub async fn call(
        &self,
        viewer: Option<ProfileId>,
        ids: &[ProfileId],
    ) -> Result<HashSet<ProfileId>, PortError> {
        let locked = self.locked.call(ids).await?;
        let mut passable: HashSet<ProfileId> = ids
            .iter()
            .copied()
            .filter(|id| !locked.contains(id))
            .collect();
        let Some(viewer) = viewer else {
            return Ok(passable);
        };
        if locked.is_empty() {
            return Ok(passable);
        }
        if locked.contains(&viewer) {
            passable.insert(viewer);
        }
        let locked: Vec<ProfileId> = locked.into_iter().collect();
        passable.extend(self.follows.approved_followees(viewer, &locked).await?);
        Ok(passable)
    }
}
