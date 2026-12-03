use crate::identity::values::AccountId;
use crate::profile::values::ProfileId;
use crate::review::entities::Review;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisclosureFacts {
    pub author_active: bool,
    pub author_private: bool,
    pub author_passable: bool,
    pub target_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disclosure {
    pub author_shown: bool,
    pub author_hidden: bool,
    pub author_id_shown: bool,
    pub media_shown: bool,
}

pub fn decide(
    review: &Review,
    viewer_account: AccountId,
    viewer_profile: Option<ProfileId>,
    facts: DisclosureFacts,
) -> Disclosure {
    let author_account = review.author_account == viewer_account;
    let known = author_account || viewer_profile == Some(review.target_profile);
    let author_hidden =
        facts.author_active && facts.author_private && !known && !facts.author_passable;
    let author_shown = facts.author_active && !author_hidden;
    let author_id_shown = author_shown || known;
    Disclosure {
        author_shown,
        author_hidden,
        author_id_shown,
        media_shown: author_id_shown && (author_account || facts.target_active),
    }
}
