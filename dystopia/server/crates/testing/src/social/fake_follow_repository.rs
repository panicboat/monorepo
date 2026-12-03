use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::shared::PortError;
use application::social::ports::FollowRepository;
use async_trait::async_trait;
use domain::profile::values::ProfileId;

struct Row {
    follower: ProfileId,
    followee: ProfileId,
    approved: bool,
}

#[derive(Default)]
pub struct FakeFollowRepository {
    rows: Mutex<Vec<Row>>,
    pub erroring: AtomicBool,
}

impl FakeFollowRepository {
    pub fn new() -> FakeFollowRepository {
        FakeFollowRepository::default()
    }

    pub fn add_approved(&self, follower: ProfileId, followee: ProfileId) {
        self.add(follower, followee, true);
    }

    pub fn add_pending(&self, follower: ProfileId, followee: ProfileId) {
        self.add(follower, followee, false);
    }

    fn add(&self, follower: ProfileId, followee: ProfileId, approved: bool) {
        self.rows.lock().unwrap().push(Row {
            follower,
            followee,
            approved,
        });
    }
}

#[async_trait]
impl FollowRepository for FakeFollowRepository {
    async fn approved_followees(
        &self,
        follower: ProfileId,
        followees: &[ProfileId],
    ) -> Result<Vec<ProfileId>, PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|row| {
                row.approved && row.follower == follower && followees.contains(&row.followee)
            })
            .map(|row| row.followee)
            .collect())
    }
}
