use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::messaging::ports::MessagingRepository;
use crate::profile::use_cases::ListVisibleProfileIds;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum GetTotalUnreadCountError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetTotalUnreadCount {
    messages: Arc<dyn MessagingRepository>,
    visible: Arc<ListVisibleProfileIds>,
}

impl GetTotalUnreadCount {
    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        visible: Arc<ListVisibleProfileIds>,
    ) -> GetTotalUnreadCount {
        GetTotalUnreadCount { messages, visible }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<i32, GetTotalUnreadCountError> {
        let counterparts = self.messages.counterpart_ids(profile).await?;
        let visible: Vec<ProfileId> = self
            .visible
            .call(&counterparts)
            .await?
            .into_iter()
            .collect();
        Ok(self.messages.total_unread_count(profile, &visible).await?)
    }
}
