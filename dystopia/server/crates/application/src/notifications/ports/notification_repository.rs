use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::notifications::values::{NotificationId, NotificationType};
use domain::profile::values::ProfileId;

use crate::shared::{Cursor, Listed, PortError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: NotificationId,
    pub recipient: ProfileId,
    pub kind: NotificationType,
    pub target_resource_id: String,
    pub actor_count: i32,
    pub latest_actor: ProfileId,
    pub latest_event_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
    pub target_post_id: Option<String>,
}

#[async_trait]
pub trait NotificationRepository: Send + Sync {
    async fn list(
        &self,
        recipient: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Notification>>, PortError>;
    async fn unread_actor_ids(&self, recipient: ProfileId) -> Result<Vec<ProfileId>, PortError>;
    async fn count_unread(
        &self,
        recipient: ProfileId,
        actors: &[ProfileId],
    ) -> Result<i32, PortError>;
    async fn mark_read(
        &self,
        id: NotificationId,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<bool, PortError>;
    async fn mark_all_read(
        &self,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<i32, PortError>;
}
