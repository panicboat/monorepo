use async_trait::async_trait;
use domain::notifications::policies::PushMessage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushTarget {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryOutcome {
    Delivered,
    Gone,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushDelivery {
    pub target: PushTarget,
    pub message: PushMessage,
}

#[async_trait]
pub trait PushSender: Send + Sync {
    async fn deliver_all(
        &self,
        deliveries: Vec<PushDelivery>,
        urgency: Urgency,
    ) -> Vec<DeliveryOutcome>;
    fn public_key(&self) -> String;
}
