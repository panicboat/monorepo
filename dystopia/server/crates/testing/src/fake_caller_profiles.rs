use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::profile::ports::CallerProfiles;
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

#[derive(Default)]
pub struct FakeCallerProfiles {
    visible: Mutex<Vec<(AccountId, ProfileId)>>,
    pub erroring: AtomicBool,
}

impl FakeCallerProfiles {
    pub fn new() -> FakeCallerProfiles {
        FakeCallerProfiles::default()
    }

    pub fn add(&self, account: AccountId, profile: ProfileId) {
        self.visible.lock().unwrap().push((account, profile));
    }

    pub fn hide_profile(&self, profile: ProfileId) {
        self.visible
            .lock()
            .unwrap()
            .retain(|(_, visible)| *visible != profile);
    }

    pub fn hide_account(&self, account: AccountId) {
        self.visible
            .lock()
            .unwrap()
            .retain(|(owner, _)| *owner != account);
    }

    fn check_connection(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

#[async_trait]
impl CallerProfiles for FakeCallerProfiles {
    async fn visible_of(
        &self,
        account: AccountId,
        limit: u32,
    ) -> Result<Vec<ProfileId>, PortError> {
        self.check_connection()?;
        Ok(self
            .visible
            .lock()
            .unwrap()
            .iter()
            .filter(|(owner, _)| *owner == account)
            .map(|(_, profile)| *profile)
            .take(limit as usize)
            .collect())
    }

    async fn visible_owner_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError> {
        self.check_connection()?;
        Ok(self
            .visible
            .lock()
            .unwrap()
            .iter()
            .find(|(_, visible)| *visible == profile)
            .map(|(owner, _)| *owner))
    }
}
