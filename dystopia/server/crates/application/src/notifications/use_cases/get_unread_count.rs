use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::notifications::ports::NotificationRepository;
use crate::profile::use_cases::ListVisibleProfileIds;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum GetUnreadCountError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetUnreadCount {
    notifications: Arc<dyn NotificationRepository>,
    visible: Arc<ListVisibleProfileIds>,
}

impl GetUnreadCount {
    pub fn new(
        notifications: Arc<dyn NotificationRepository>,
        visible: Arc<ListVisibleProfileIds>,
    ) -> GetUnreadCount {
        GetUnreadCount {
            notifications,
            visible,
        }
    }

    pub async fn call(&self, recipient: ProfileId) -> Result<i32, GetUnreadCountError> {
        let actors = self.notifications.unread_actor_ids(recipient).await?;
        let visible: Vec<ProfileId> = self.visible.call(&actors).await?.into_iter().collect();
        Ok(self.notifications.count_unread(recipient, &visible).await?)
    }
}
