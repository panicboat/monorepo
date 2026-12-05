use std::collections::HashMap;
use std::sync::Mutex;

use application::notifications::ports::{DeliveryOutcome, PushDelivery, PushSender, Urgency};
use async_trait::async_trait;

const PUBLIC_KEY: &str = "BFakeVapidPublicKey";

#[derive(Default)]
pub struct FakePushSender {
    pub sent: Mutex<Vec<(PushDelivery, Urgency)>>,
    pub outcomes: Mutex<HashMap<String, DeliveryOutcome>>,
}

impl FakePushSender {
    pub fn new() -> FakePushSender {
        FakePushSender::default()
    }

    pub fn answer(&self, endpoint: &str, outcome: DeliveryOutcome) {
        self.outcomes
            .lock()
            .unwrap()
            .insert(endpoint.to_string(), outcome);
    }
}

#[async_trait]
impl PushSender for FakePushSender {
    async fn deliver_all(
        &self,
        deliveries: Vec<PushDelivery>,
        urgency: Urgency,
    ) -> Vec<DeliveryOutcome> {
        let outcomes = self.outcomes.lock().unwrap();
        let mut sent = self.sent.lock().unwrap();
        deliveries
            .into_iter()
            .map(|delivery| {
                let outcome = outcomes
                    .get(&delivery.target.endpoint)
                    .copied()
                    .unwrap_or(DeliveryOutcome::Delivered);
                sent.push((delivery, urgency));
                outcome
            })
            .collect()
    }

    fn public_key(&self) -> String {
        PUBLIC_KEY.to_string()
    }
}
