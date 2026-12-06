use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::notifications::ports::PushSubscriptionRepository;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum GetPushSubscriptionStatusError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetPushSubscriptionStatus {
    subscriptions: Arc<dyn PushSubscriptionRepository>,
}

impl GetPushSubscriptionStatus {
    pub fn new(subscriptions: Arc<dyn PushSubscriptionRepository>) -> GetPushSubscriptionStatus {
        GetPushSubscriptionStatus { subscriptions }
    }

    pub async fn call(
        &self,
        profile: ProfileId,
        endpoint: &str,
    ) -> Result<bool, GetPushSubscriptionStatusError> {
        Ok(self.subscriptions.subscribed(profile, endpoint).await?)
    }
}
