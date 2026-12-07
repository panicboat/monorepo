use std::sync::Arc;

use application::profile::use_cases::{ListLockedProfileIds, ListVisibleProfileIds};
use application::social::use_cases::{
    FollowsApproved, ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};
use testing::profile::FakeProfileRepository;
use testing::social::{FakeBlockRepository, FakeFollowRepository};

pub use crate::profile::support::{ACCOUNT, account, profile, record};

pub const VIEWER: &str = "0190a000-0000-7000-8000-000000000011";
pub const OTHER: &str = "0190a000-0000-7000-8000-000000000012";
pub const BLOCKED_BY_VIEWER: &str = "0190a000-0000-7000-8000-000000000013";
pub const BLOCKER_OF_VIEWER: &str = "0190a000-0000-7000-8000-000000000014";
pub const INACTIVE: &str = "0190a000-0000-7000-8000-000000000015";
pub const LOCKED: &str = "0190a000-0000-7000-8000-000000000016";
pub const SECOND_LOCKED: &str = "0190a000-0000-7000-8000-000000000017";
pub const UNKNOWN: &str = "0190a000-0000-7000-8000-000000000018";

pub struct Fixture {
    pub profiles: Arc<FakeProfileRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            profiles: Arc::new(FakeProfileRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            follows: Arc::new(FakeFollowRepository::new()),
        }
    }

    pub fn follows_approved(&self) -> FollowsApproved {
        FollowsApproved::new(self.follows.clone())
    }

    pub fn list_blocked_profile_ids(&self) -> ListBlockedProfileIds {
        ListBlockedProfileIds::new(self.blocks.clone())
    }

    pub fn list_reachable_profile_ids(&self) -> ListReachableProfileIds {
        ListReachableProfileIds::new(
            Arc::new(ListVisibleProfileIds::new(self.profiles.clone())),
            Arc::new(self.list_blocked_profile_ids()),
        )
    }

    pub fn list_lock_passable_profile_ids(&self) -> ListLockPassableProfileIds {
        ListLockPassableProfileIds::new(
            Arc::new(ListLockedProfileIds::new(self.profiles.clone())),
            self.follows.clone(),
        )
    }
}
