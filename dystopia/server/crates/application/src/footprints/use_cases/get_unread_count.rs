use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::footprints::ports::FootprintsRepository;
use crate::profile::use_cases::ListVisibleProfileIds;
use crate::shared::PortError;
use crate::social::use_cases::ListBlockedProfileIds;

#[derive(Debug, thiserror::Error)]
pub enum GetUnreadCountError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetUnreadCount {
    footprints: Arc<dyn FootprintsRepository>,
    visible: Arc<ListVisibleProfileIds>,
    blocked: Arc<ListBlockedProfileIds>,
}

impl GetUnreadCount {
    pub fn new(
        footprints: Arc<dyn FootprintsRepository>,
        visible: Arc<ListVisibleProfileIds>,
        blocked: Arc<ListBlockedProfileIds>,
    ) -> GetUnreadCount {
        GetUnreadCount {
            footprints,
            visible,
            blocked,
        }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<i32, GetUnreadCountError> {
        let unread = self.footprints.unread_visitor_ids(profile).await?;
        let listed = self.visible.call(&unread).await?;
        let blocked = self.blocked.call(profile).await?;
        let count = listed.difference(&blocked).count();
        // FALLBACK: saturates at i32::MAX, as a profile cannot have that many visitors.
        Ok(i32::try_from(count).unwrap_or(i32::MAX))
    }
}
