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
    async fn only_visible_of(&self, account: AccountId) -> Result<Option<ProfileId>, PortError> {
        self.check_connection()?;
        let visible = self.visible.lock().unwrap();
        let mut profiles = visible
            .iter()
            .filter(|(owner, _)| *owner == account)
            .map(|(_, profile)| *profile);
        Ok(match (profiles.next(), profiles.next()) {
            (Some(profile), None) => Some(profile),
            _ => None,
        })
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
