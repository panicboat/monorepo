use std::sync::Arc;

use domain::messaging::values::{MessageId, ThreadId};
use domain::profile::values::ProfileId;

use crate::messaging::ports::MessagingRepository;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum MarkReadError {
    #[error("thread not found")]
    ThreadNotFound,
    #[error("viewer is not a thread participant")]
    Forbidden,
    #[error("message is not in the thread")]
    MessageNotInThread,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct MarkRead {
    messages: Arc<dyn MessagingRepository>,
    clock: Arc<dyn Clock>,
}

impl MarkRead {
    pub fn new(messages: Arc<dyn MessagingRepository>, clock: Arc<dyn Clock>) -> MarkRead {
        MarkRead { messages, clock }
    }

    pub async fn call(
        &self,
        thread_id: &str,
        viewer: ProfileId,
        message_id: &str,
    ) -> Result<(), MarkReadError> {
        let id = ThreadId::parse(thread_id).ok_or(MarkReadError::ThreadNotFound)?;
        let thread = self
            .messages
            .find_thread(id)
            .await?
            .ok_or(MarkReadError::ThreadNotFound)?;
        if !thread.includes(viewer) {
            return Err(MarkReadError::Forbidden);
        }
        let last_read = self.last_read(thread.id, message_id).await?;
        self.messages
            .upsert_read_state(thread.id, viewer, last_read, self.clock.now())
            .await?;
        Ok(())
    }

    async fn last_read(
        &self,
        thread: ThreadId,
        message_id: &str,
    ) -> Result<Option<MessageId>, MarkReadError> {
        if message_id.is_empty() {
            return Ok(None);
        }
        let message = MessageId::parse(message_id).ok_or(MarkReadError::MessageNotInThread)?;
        if !self.messages.message_in_thread(thread, message).await? {
            return Err(MarkReadError::MessageNotInThread);
        }
        Ok(Some(message))
    }
}
