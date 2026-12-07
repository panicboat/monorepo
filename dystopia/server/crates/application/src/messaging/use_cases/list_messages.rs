use std::sync::Arc;

use domain::messaging::values::ThreadId;
use domain::profile::values::ProfileId;

use crate::messaging::ports::{Message, MessagingRepository};
use crate::profile::use_cases::GetVisibleProfile;
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, PortError};

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePage {
    pub messages: Vec<Message>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
    pub hidden_sender: Option<ProfileId>,
}

#[derive(Debug, thiserror::Error)]
pub enum ListMessagesError {
    #[error("thread not found")]
    ThreadNotFound,
    #[error("viewer is not a thread participant")]
    Forbidden,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct ListMessages {
    messages: Arc<dyn MessagingRepository>,
    profiles: Arc<GetVisibleProfile>,
}

impl ListMessages {
    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        profiles: Arc<GetVisibleProfile>,
    ) -> ListMessages {
        ListMessages { messages, profiles }
    }

    pub async fn call(
        &self,
        thread_id: &str,
        viewer: ProfileId,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<MessagePage, ListMessagesError> {
        let limit = message_limit(limit);
        let id = ThreadId::parse(thread_id).ok_or(ListMessagesError::ThreadNotFound)?;
        let thread = self
            .messages
            .find_thread(id)
            .await?
            .ok_or(ListMessagesError::ThreadNotFound)?;
        if !thread.includes(viewer) {
            return Err(ListMessagesError::Forbidden);
        }
        let messages = &*self.messages;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                messages
                    .list_messages(thread.id, after.as_ref(), limit + 1)
                    .await
            },
            |rows| async move { Ok::<_, PortError>(rows) },
        )
        .await?;
        let hidden_sender = self
            .hidden_counterpart(thread.counterpart_of(viewer))
            .await?;
        Ok(MessagePage {
            messages: page.items,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
            hidden_sender,
        })
    }

    async fn hidden_counterpart(
        &self,
        counterpart: Option<ProfileId>,
    ) -> Result<Option<ProfileId>, PortError> {
        let Some(counterpart) = counterpart else {
            return Ok(None);
        };
        let visible = self.profiles.call(counterpart).await?.is_some();
        Ok((!visible).then_some(counterpart))
    }
}

fn message_limit(raw: i32) -> u32 {
    match u32::try_from(raw) {
        Ok(0) | Err(_) => DEFAULT_LIMIT,
        Ok(limit) => limit.min(MAX_LIMIT),
    }
}
