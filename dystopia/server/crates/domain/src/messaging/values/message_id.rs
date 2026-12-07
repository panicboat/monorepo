use std::fmt;

use uuid::Uuid;

use crate::shared::uuid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageId(Uuid);

impl MessageId {
    pub fn new(id: Uuid) -> MessageId {
        MessageId(id)
    }

    pub fn generate() -> MessageId {
        MessageId(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub fn parse(value: &str) -> Option<MessageId> {
        uuid_format::parse(value).map(MessageId)
    }
}

impl fmt::Display for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
