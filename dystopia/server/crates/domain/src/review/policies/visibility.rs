use std::collections::HashSet;

use crate::profile::values::ProfileId;
use crate::review::entities::Review;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityFacts {
    pub active: HashSet<ProfileId>,
    pub reachable: HashSet<ProfileId>,
    pub passable: HashSet<ProfileId>,
    pub blocked: HashSet<ProfileId>,
}

pub fn owner_shown(viewer: ProfileId, owner: ProfileId, facts: &VisibilityFacts) -> bool {
    viewer == owner || reachable_and_passable(owner, facts)
}

pub fn on_page(
    viewer: ProfileId,
    owner: ProfileId,
    review: &Review,
    facts: &VisibilityFacts,
) -> bool {
    if viewer == owner {
        return true;
    }
    if !owner_shown(viewer, owner, facts) {
        return false;
    }
    if review.author_profile != owner {
        return !facts.blocked.contains(&review.author_profile);
    }
    let target = review.target_profile;
    if facts.blocked.contains(&target) {
        return false;
    }
    !facts.active.contains(&target) || reachable_and_passable(target, facts)
}

pub fn in_recent(review: &Review, facts: &VisibilityFacts) -> bool {
    let target = review.target_profile;
    !facts.blocked.contains(&review.author_profile)
        && !facts.blocked.contains(&target)
        && facts.active.contains(&target)
        && reachable_and_passable(target, facts)
}

pub fn readable(viewer: ProfileId, review: &Review, facts: &VisibilityFacts) -> bool {
    [review.target_profile, review.author_profile]
        .into_iter()
        .any(|owner| facts.active.contains(&owner) && on_page(viewer, owner, review, facts))
}

fn reachable_and_passable(profile: ProfileId, facts: &VisibilityFacts) -> bool {
    facts.reachable.contains(&profile) && facts.passable.contains(&profile)
}
