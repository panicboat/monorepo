use std::sync::Arc;

use application::social::use_cases::{
    FollowsApproved, ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};
use infrastructure::postgres::social::{PgBlockRepository, PgFollowRepository};
use sqlx::PgPool;

use super::profile::ProfileUseCases;

pub struct SocialUseCases {
    pub follows_approved: Arc<FollowsApproved>,
    pub list_blocked_profile_ids: Arc<ListBlockedProfileIds>,
    pub list_reachable_profile_ids: Arc<ListReachableProfileIds>,
    pub list_lock_passable_profile_ids: Arc<ListLockPassableProfileIds>,
}

pub fn use_cases(pool: &PgPool, profile: &ProfileUseCases) -> SocialUseCases {
    let blocks = Arc::new(PgBlockRepository::new(pool.clone()));
    let follows = Arc::new(PgFollowRepository::new(pool.clone()));
    let blocked = Arc::new(ListBlockedProfileIds::new(blocks));
    SocialUseCases {
        follows_approved: Arc::new(FollowsApproved::new(follows.clone())),
        list_reachable_profile_ids: Arc::new(ListReachableProfileIds::new(
            profile.list_visible_profile_ids.clone(),
            blocked.clone(),
        )),
        list_lock_passable_profile_ids: Arc::new(ListLockPassableProfileIds::new(
            profile.list_locked_profile_ids.clone(),
            follows,
        )),
        list_blocked_profile_ids: blocked,
    }
}
