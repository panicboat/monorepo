use crate::notifications::values::NotificationType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preferences {
    pub comment: bool,
    pub like: bool,
    pub reply: bool,
    pub follow: bool,
    pub mention: bool,
    pub quote: bool,
    pub message: bool,
    pub footprint_unread_badge: bool,
    pub footprints_record_my_visits: bool,
}

impl Preferences {
    pub fn allows(&self, kind: NotificationType) -> bool {
        match kind {
            NotificationType::Like => self.like,
            NotificationType::Comment => self.comment,
            NotificationType::Reply => self.reply,
            NotificationType::Mention => self.mention,
            NotificationType::Quote => self.quote,
            NotificationType::FollowRequest | NotificationType::Follow => self.follow,
            NotificationType::Message => self.message,
        }
    }
}

impl Default for Preferences {
    fn default() -> Preferences {
        Preferences {
            comment: true,
            like: true,
            reply: true,
            follow: true,
            mention: true,
            quote: true,
            message: true,
            footprint_unread_badge: true,
            footprints_record_my_visits: true,
        }
    }
}
