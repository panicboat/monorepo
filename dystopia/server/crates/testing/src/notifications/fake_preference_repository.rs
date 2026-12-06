use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::notifications::ports::PreferenceRepository;
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::notifications::values::Preferences;
use domain::profile::values::ProfileId;

#[derive(Default)]
pub struct FakePreferenceRepository {
    rows: Mutex<HashMap<ProfileId, Preferences>>,
    pub erroring: AtomicBool,
}

impl FakePreferenceRepository {
    pub fn new() -> FakePreferenceRepository {
        FakePreferenceRepository::default()
    }

    pub fn insert(&self, profile: ProfileId, preferences: Preferences) {
        self.rows.lock().unwrap().insert(profile, preferences);
    }

    pub fn stored(&self, profile: ProfileId) -> Option<Preferences> {
        self.rows.lock().unwrap().get(&profile).copied()
    }

    fn fail_if_erroring(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

#[async_trait]
impl PreferenceRepository for FakePreferenceRepository {
    async fn find(&self, profile: ProfileId) -> Result<Option<Preferences>, PortError> {
        self.fail_if_erroring()?;
        Ok(self.stored(profile))
    }

    async fn upsert(
        &self,
        profile: ProfileId,
        preferences: &Preferences,
        _now: DateTime<Utc>,
    ) -> Result<Preferences, PortError> {
        self.fail_if_erroring()?;
        self.insert(profile, *preferences);
        Ok(*preferences)
    }
}
