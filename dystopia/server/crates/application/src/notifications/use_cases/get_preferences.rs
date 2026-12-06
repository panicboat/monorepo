use std::sync::Arc;

use domain::notifications::values::Preferences;
use domain::profile::values::ProfileId;

use crate::notifications::ports::PreferenceRepository;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum GetPreferencesError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetPreferences {
    preferences: Arc<dyn PreferenceRepository>,
}

impl GetPreferences {
    pub fn new(preferences: Arc<dyn PreferenceRepository>) -> GetPreferences {
        GetPreferences { preferences }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<Preferences, GetPreferencesError> {
        Ok(self.preferences.find(profile).await?.unwrap_or_default())
    }
}
