use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::notifications::ports::PushSubscriptionRepository;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum UnregisterPushSubscriptionError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct UnregisterPushSubscription {
    subscriptions: Arc<dyn PushSubscriptionRepository>,
}

impl UnregisterPushSubscription {
    pub fn new(subscriptions: Arc<dyn PushSubscriptionRepository>) -> UnregisterPushSubscription {
        UnregisterPushSubscription { subscriptions }
    }

    pub async fn call(
        &self,
        profile: ProfileId,
        endpoint: &str,
    ) -> Result<(), UnregisterPushSubscriptionError> {
        Ok(self
            .subscriptions
            .delete_for_profile(profile, endpoint)
            .await?)
    }
}
