use crate::shared::text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageContent(String);

impl MessageContent {
    pub fn parse(value: &str) -> Option<MessageContent> {
        if text::is_blank(value) {
            None
        } else {
            Some(MessageContent(value.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
