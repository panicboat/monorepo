use std::sync::Arc;

use domain::identity::values::AccountId;
use domain::notifications::values::{PushEndpoint, PushKey};
use domain::profile::values::ProfileId;

use crate::notifications::ports::PushSubscriptionRepository;
use crate::shared::{Clock, PortError};

const UNKNOWN_PUSH_SERVICE: &str = "endpoint is not a known push service";
const MALFORMED_KEYS: &str = "subscription keys are malformed";

#[derive(Debug, thiserror::Error)]
pub enum RegisterPushSubscriptionError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct RegisterPushSubscription {
    subscriptions: Arc<dyn PushSubscriptionRepository>,
    clock: Arc<dyn Clock>,
}

impl RegisterPushSubscription {
    pub fn new(
        subscriptions: Arc<dyn PushSubscriptionRepository>,
        clock: Arc<dyn Clock>,
    ) -> RegisterPushSubscription {
        RegisterPushSubscription {
            subscriptions,
            clock,
        }
    }

    pub async fn call(
        &self,
        account: AccountId,
        profile: ProfileId,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
    ) -> Result<(), RegisterPushSubscriptionError> {
        let endpoint = PushEndpoint::parse(endpoint)
            .ok_or(RegisterPushSubscriptionError::Invalid(UNKNOWN_PUSH_SERVICE))?;
        let (Some(p256dh), Some(auth)) = (PushKey::parse(p256dh), PushKey::parse(auth)) else {
            return Err(RegisterPushSubscriptionError::Invalid(MALFORMED_KEYS));
        };
        self.subscriptions
            .upsert(
                account,
                profile,
                endpoint.as_str(),
                p256dh.as_str(),
                auth.as_str(),
                self.clock.now(),
            )
            .await?;
        Ok(())
    }
}
