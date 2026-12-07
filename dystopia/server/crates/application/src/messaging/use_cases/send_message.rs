use std::sync::Arc;

use domain::messaging::policies::SendRestriction;
use domain::messaging::values::{MessageContent, ThreadId, ThreadPair};
use domain::notifications::values::NotificationType;
use domain::profile::values::ProfileId;

use crate::messaging::ports::{Message, MessagingRepository};
use crate::messaging::use_cases::CheckSendRestriction;
use crate::notifications::use_cases::{SendPush, SendPushInput};
use crate::profile::use_cases::GetVisibleProfile;
use crate::shared::{Clock, PortError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendMessageInput {
    pub sender: ProfileId,
    pub content: String,
    pub thread_id: Option<String>,
    pub recipient: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SendMessageError {
    #[error("content is required")]
    EmptyContent,
    #[error("{0}")]
    RecipientUnresolved(&'static str),
    #[error("sender == recipient")]
    SelfMessage,
    #[error("follow required")]
    FollowRequired,
    #[error("blocked")]
    Blocked,
    #[error("sender is not a thread participant")]
    ThreadMembership,
    #[error("thread not found")]
    ThreadNotFound,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct SendMessage {
    messages: Arc<dyn MessagingRepository>,
    profiles: Arc<GetVisibleProfile>,
    restriction: Arc<CheckSendRestriction>,
    push: Arc<SendPush>,
    clock: Arc<dyn Clock>,
}

impl SendMessage {
    const RECIPIENT_REQUIRED: &'static str = "thread_id or recipient_profile_id required";
    const RECIPIENT_NOT_FOUND: &'static str = "recipient not found";

    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        profiles: Arc<GetVisibleProfile>,
        restriction: Arc<CheckSendRestriction>,
        push: Arc<SendPush>,
        clock: Arc<dyn Clock>,
    ) -> SendMessage {
        SendMessage {
            messages,
            profiles,
            restriction,
            push,
            clock,
        }
    }

    pub async fn call(&self, input: SendMessageInput) -> Result<Message, SendMessageError> {
        let content =
            MessageContent::parse(&input.content).ok_or(SendMessageError::EmptyContent)?;
        let sender = input.sender;
        let recipient = self.resolve_recipient(&input).await?;
        if sender == recipient {
            return Err(SendMessageError::SelfMessage);
        }
        if self.profiles.call(recipient).await?.is_none() {
            return Err(SendMessageError::RecipientUnresolved(
                Self::RECIPIENT_NOT_FOUND,
            ));
        }
        match self.restriction.call(sender, recipient).await? {
            Some(SendRestriction::Blocked) => return Err(SendMessageError::Blocked),
            Some(SendRestriction::FollowRequired) => return Err(SendMessageError::FollowRequired),
            None => {}
        }
        let now = self.clock.now();
        let thread = self
            .messages
            .upsert_thread(ThreadPair::new(sender, recipient), now)
            .await?;
        let message = self
            .messages
            .insert_message(thread.id, sender, &content, now)
            .await?;
        self.push
            .call(SendPushInput {
                recipient,
                kind: NotificationType::Message,
                actor: sender,
                post_id: None,
                thread_id: Some(thread.id.to_string()),
                excerpt: Some(input.content),
            })
            .await;
        Ok(message)
    }

    async fn resolve_recipient(
        &self,
        input: &SendMessageInput,
    ) -> Result<ProfileId, SendMessageError> {
        let not_found = || SendMessageError::RecipientUnresolved(Self::RECIPIENT_NOT_FOUND);
        if let Some(thread_id) = input.thread_id.as_deref().filter(|id| !id.is_empty()) {
            let id = ThreadId::parse(thread_id).ok_or(SendMessageError::ThreadNotFound)?;
            let thread = self
                .messages
                .find_thread(id)
                .await?
                .ok_or(SendMessageError::ThreadNotFound)?;
            if !thread.includes(input.sender) {
                return Err(SendMessageError::ThreadMembership);
            }
            return thread.counterpart_of(input.sender).ok_or_else(not_found);
        }
        match input.recipient.as_deref().filter(|id| !id.is_empty()) {
            Some(recipient) => ProfileId::parse(recipient).ok_or_else(not_found),
            None => Err(SendMessageError::RecipientUnresolved(
                Self::RECIPIENT_REQUIRED,
            )),
        }
    }
}
