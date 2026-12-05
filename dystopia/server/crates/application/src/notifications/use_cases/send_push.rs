use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use domain::notifications::policies::{PushMessage, PushMessageInput, PushProfile, push_message};
use domain::notifications::values::NotificationType;
use domain::profile::values::ProfileId;

use crate::notifications::ports::{
    DeliveryOutcome, PushDelivery, PushSender, PushSubscription, PushSubscriptionRepository,
    PushTarget, Urgency,
};
use crate::notifications::use_cases::GetPreferences;
use crate::profile::use_cases::{GetVisibleProfile, ListAccountVisibleProfileIds, VisibleProfile};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendPushInput {
    pub recipient: ProfileId,
    pub kind: NotificationType,
    pub actor: ProfileId,
    pub post_id: Option<String>,
    pub thread_id: Option<String>,
    pub excerpt: Option<String>,
}

pub struct SendPush {
    sender: Option<Arc<dyn PushSender>>,
    preferences: Arc<GetPreferences>,
    profiles: Arc<GetVisibleProfile>,
    account_profiles: Arc<ListAccountVisibleProfileIds>,
    subscriptions: Arc<dyn PushSubscriptionRepository>,
}

impl SendPush {
    pub fn new(
        sender: Option<Arc<dyn PushSender>>,
        preferences: Arc<GetPreferences>,
        profiles: Arc<GetVisibleProfile>,
        account_profiles: Arc<ListAccountVisibleProfileIds>,
        subscriptions: Arc<dyn PushSubscriptionRepository>,
    ) -> SendPush {
        SendPush {
            sender,
            preferences,
            profiles,
            account_profiles,
            subscriptions,
        }
    }

    pub async fn call(&self, input: SendPushInput) {
        // FALLBACK: An environment without a VAPID key sends nothing.
        let Some(sender) = &self.sender else {
            return;
        };
        if let Err(error) = self.send(sender.as_ref(), &input).await {
            // SILENT: A push that cannot be sent must not fail the action that triggered it.
            eprintln!("[Notifications::SendPush] Failed to send a push: {error}");
        }
    }

    async fn send(
        &self,
        sender: &dyn PushSender,
        input: &SendPushInput,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let preferences = self.preferences.call(input.recipient).await?;
        if !preferences.allows(input.kind) {
            return Ok(());
        }
        let recipient = self.profiles.call(input.recipient).await?;
        let actor = self.profiles.call(input.actor).await?;
        let (Some(recipient), Some(actor)) = (recipient, actor) else {
            return Ok(());
        };
        let subscriptions = self.subscriptions.list_by_profile(input.recipient).await?;
        if subscriptions.is_empty() {
            return Ok(());
        }
        let account_profiles = self.account_profiles.call(recipient.account).await?;
        let endpoints: Vec<String> = subscriptions
            .iter()
            .map(|subscription| subscription.endpoint.clone())
            .collect();
        let counts = self
            .subscriptions
            .profile_counts_by_endpoint(&account_profiles, &endpoints)
            .await?;
        let mut payloads: HashMap<bool, String> = HashMap::new();
        let deliveries = subscriptions
            .iter()
            .map(|subscription| {
                let shared_device = counts.get(&subscription.endpoint).copied().unwrap_or(0) > 1;
                let payload = payloads
                    .entry(shared_device)
                    .or_insert_with(|| payload(input, &actor, &recipient, shared_device))
                    .clone();
                PushDelivery {
                    target: target(subscription),
                    payload,
                }
            })
            .collect();
        let urgency = if input.kind == NotificationType::Message {
            Urgency::High
        } else {
            Urgency::Normal
        };
        let outcomes = sender.deliver_all(deliveries, urgency).await;
        for (subscription, outcome) in subscriptions.iter().zip(outcomes) {
            if outcome == DeliveryOutcome::Gone {
                self.subscriptions
                    .delete_by_endpoint(&subscription.endpoint)
                    .await?;
            }
        }
        Ok(())
    }
}

fn target(subscription: &PushSubscription) -> PushTarget {
    PushTarget {
        endpoint: subscription.endpoint.clone(),
        p256dh: subscription.p256dh.clone(),
        auth: subscription.auth.clone(),
    }
}

fn push_profile(profile: &VisibleProfile) -> PushProfile {
    PushProfile {
        id: profile.id,
        username: profile.username.clone(),
        display_name: profile.display_name.clone().unwrap_or_default(),
    }
}

fn payload(
    input: &SendPushInput,
    actor: &VisibleProfile,
    recipient: &VisibleProfile,
    shared_device: bool,
) -> String {
    json(&push_message::build(PushMessageInput {
        kind: input.kind,
        actor: push_profile(actor),
        recipient: push_profile(recipient),
        shared_device,
        post_id: input.post_id.clone(),
        thread_id: input.thread_id.clone(),
        excerpt: input.excerpt.clone(),
    }))
}

// Not serde_json: application takes no serialization dependency, so Ruby's JSON.generate escaping is written out.
fn json(message: &PushMessage) -> String {
    format!(
        "{{\"title\":{},\"body\":{},\"url\":{}}}",
        json_string(&message.title),
        json_string(&message.body),
        json_string(&message.url)
    )
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(control))),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
