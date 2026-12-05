use std::sync::Arc;

use domain::identity::values::AccountId;

use crate::notifications::ports::PushSubscriptionRepository;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum ClaimPushEndpointError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct ClaimPushEndpoint {
    subscriptions: Arc<dyn PushSubscriptionRepository>,
}

impl ClaimPushEndpoint {
    pub fn new(subscriptions: Arc<dyn PushSubscriptionRepository>) -> ClaimPushEndpoint {
        ClaimPushEndpoint { subscriptions }
    }

    pub async fn call(
        &self,
        account: AccountId,
        endpoint: &str,
    ) -> Result<(), ClaimPushEndpointError> {
        Ok(self
            .subscriptions
            .release_endpoint(account, endpoint)
            .await?)
    }
}
