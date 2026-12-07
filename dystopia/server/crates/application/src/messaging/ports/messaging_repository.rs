use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::messaging::values::{MessageContent, MessageId, ThreadId, ThreadPair};
use domain::profile::values::ProfileId;

use crate::shared::{Cursor, Listed, PortError};

// A purged profile leaves its side of the thread and its messages' sender empty, so these are optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: ThreadId,
    pub profile_a: Option<ProfileId>,
    pub profile_b: Option<ProfileId>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Thread {
    pub fn includes(&self, profile: ProfileId) -> bool {
        self.profile_a == Some(profile) || self.profile_b == Some(profile)
    }

    // None for a profile outside the thread as well as for a purged counterpart, so check `includes` first.
    pub fn counterpart_of(&self, viewer: ProfileId) -> Option<ProfileId> {
        if self.profile_a == Some(viewer) {
            self.profile_b
        } else if self.profile_b == Some(viewer) {
            self.profile_a
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: MessageId,
    pub thread_id: ThreadId,
    pub sender: Option<ProfileId>,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[async_trait]
pub trait MessagingRepository: Send + Sync {
    async fn upsert_thread(
        &self,
        pair: ThreadPair,
        now: DateTime<Utc>,
    ) -> Result<Thread, PortError>;
    async fn find_thread(&self, id: ThreadId) -> Result<Option<Thread>, PortError>;
    async fn insert_message(
        &self,
        thread: ThreadId,
        sender: ProfileId,
        content: &MessageContent,
        now: DateTime<Utc>,
    ) -> Result<Message, PortError>;
    async fn last_message(&self, thread: ThreadId) -> Result<Option<Message>, PortError>;
    async fn unread_count(&self, thread: ThreadId, profile: ProfileId) -> Result<i32, PortError>;
    async fn list_threads(
        &self,
        profile: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Thread>>, PortError>;
    async fn list_messages(
        &self,
        thread: ThreadId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Message>>, PortError>;
    async fn message_in_thread(
        &self,
        thread: ThreadId,
        message: MessageId,
    ) -> Result<bool, PortError>;
    async fn upsert_read_state(
        &self,
        thread: ThreadId,
        profile: ProfileId,
        last_read: Option<MessageId>,
        now: DateTime<Utc>,
    ) -> Result<(), PortError>;
    async fn counterpart_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError>;
    async fn total_unread_count(
        &self,
        profile: ProfileId,
        senders: &[ProfileId],
    ) -> Result<i32, PortError>;
}
