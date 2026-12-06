#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationType {
    Like,
    Comment,
    Reply,
    FollowRequest,
    Follow,
    Mention,
    Quote,
    Message,
}

impl NotificationType {
    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationType::Like => "like",
            NotificationType::Comment => "comment",
            NotificationType::Reply => "reply",
            NotificationType::FollowRequest => "follow_request",
            NotificationType::Follow => "follow",
            NotificationType::Mention => "mention",
            NotificationType::Quote => "quote",
            NotificationType::Message => "message",
        }
    }

    pub fn parse(name: &str) -> Option<NotificationType> {
        match name {
            "like" => Some(NotificationType::Like),
            "comment" => Some(NotificationType::Comment),
            "reply" => Some(NotificationType::Reply),
            "follow_request" => Some(NotificationType::FollowRequest),
            "follow" => Some(NotificationType::Follow),
            "mention" => Some(NotificationType::Mention),
            "quote" => Some(NotificationType::Quote),
            "message" => Some(NotificationType::Message),
            _ => None,
        }
    }
}
