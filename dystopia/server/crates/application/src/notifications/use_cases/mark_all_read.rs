use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::notifications::ports::NotificationRepository;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum MarkAllReadError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct MarkAllRead {
    notifications: Arc<dyn NotificationRepository>,
    clock: Arc<dyn Clock>,
}

impl MarkAllRead {
    pub fn new(
        notifications: Arc<dyn NotificationRepository>,
        clock: Arc<dyn Clock>,
    ) -> MarkAllRead {
        MarkAllRead {
            notifications,
            clock,
        }
    }

    pub async fn call(&self, recipient: ProfileId) -> Result<i32, MarkAllReadError> {
        Ok(self
            .notifications
            .mark_all_read(recipient, self.clock.now())
            .await?)
    }
}
