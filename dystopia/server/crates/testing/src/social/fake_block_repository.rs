use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::shared::PortError;
use application::social::ports::BlockRepository;
use async_trait::async_trait;
use domain::profile::values::ProfileId;

#[derive(Default)]
pub struct FakeBlockRepository {
    blocks: Mutex<Vec<(ProfileId, ProfileId)>>,
    pub erroring: AtomicBool,
}

impl FakeBlockRepository {
    pub fn new() -> FakeBlockRepository {
        FakeBlockRepository::default()
    }

    pub fn add(&self, blocker: ProfileId, blocked: ProfileId) {
        self.blocks.lock().unwrap().push((blocker, blocked));
    }
}

#[async_trait]
impl BlockRepository for FakeBlockRepository {
    async fn blocked_either_way(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        let mut others = Vec::new();
        for (blocker, blocked) in self.blocks.lock().unwrap().iter() {
            let other = if *blocker == profile {
                *blocked
            } else if *blocked == profile {
                *blocker
            } else {
                continue;
            };
            if !others.contains(&other) {
                others.push(other);
            }
        }
        Ok(others)
    }
}
