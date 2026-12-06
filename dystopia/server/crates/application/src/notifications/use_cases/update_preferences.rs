use std::sync::Arc;

use domain::notifications::values::Preferences;
use domain::profile::values::ProfileId;

use crate::notifications::ports::PreferenceRepository;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum UpdatePreferencesError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct UpdatePreferences {
    preferences: Arc<dyn PreferenceRepository>,
    clock: Arc<dyn Clock>,
}

impl UpdatePreferences {
    pub fn new(
        preferences: Arc<dyn PreferenceRepository>,
        clock: Arc<dyn Clock>,
    ) -> UpdatePreferences {
        UpdatePreferences { preferences, clock }
    }

    pub async fn call(
        &self,
        profile: ProfileId,
        preferences: Preferences,
    ) -> Result<Preferences, UpdatePreferencesError> {
        Ok(self
            .preferences
            .upsert(profile, &preferences, self.clock.now())
            .await?)
    }
}
