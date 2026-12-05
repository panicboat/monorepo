use std::sync::Arc;

use domain::notifications::values::NotificationId;
use domain::profile::values::ProfileId;

use crate::notifications::ports::NotificationRepository;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum MarkReadError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct MarkRead {
    notifications: Arc<dyn NotificationRepository>,
    clock: Arc<dyn Clock>,
}

impl MarkRead {
    pub fn new(notifications: Arc<dyn NotificationRepository>, clock: Arc<dyn Clock>) -> MarkRead {
        MarkRead {
            notifications,
            clock,
        }
    }

    pub async fn call(&self, recipient: ProfileId, id: &str) -> Result<(), MarkReadError> {
        // Not an error: an unreadable id matches no notification, like the id of another recipient.
        let Some(id) = NotificationId::parse(id) else {
            return Ok(());
        };
        self.notifications
            .mark_read(id, recipient, self.clock.now())
            .await?;
        Ok(())
    }
}
