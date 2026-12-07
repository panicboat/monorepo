#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendRestriction {
    Blocked,
    FollowRequired,
}

pub fn decide(
    blocked_either_way: bool,
    sender_is_cast: bool,
    sender_follows_recipient_approved: bool,
) -> Option<SendRestriction> {
    if blocked_either_way {
        return Some(SendRestriction::Blocked);
    }
    if sender_is_cast || sender_follows_recipient_approved {
        return None;
    }
    Some(SendRestriction::FollowRequired)
}
