use std::sync::Arc;

use crate::notifications::ports::PushSender;

pub struct GetPushConfig {
    sender: Option<Arc<dyn PushSender>>,
}

impl GetPushConfig {
    pub fn new(sender: Option<Arc<dyn PushSender>>) -> GetPushConfig {
        GetPushConfig { sender }
    }

    pub fn call(&self) -> String {
        // FALLBACK: An environment without a VAPID key offers an empty key, so clients do not subscribe.
        self.sender
            .as_ref()
            .map(|sender| sender.public_key())
            .unwrap_or_default()
    }
}
