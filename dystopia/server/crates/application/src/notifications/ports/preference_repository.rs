use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::notifications::values::Preferences;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[async_trait]
pub trait PreferenceRepository: Send + Sync {
    async fn find(&self, profile: ProfileId) -> Result<Option<Preferences>, PortError>;
    async fn upsert(
        &self,
        profile: ProfileId,
        preferences: &Preferences,
        now: DateTime<Utc>,
    ) -> Result<Preferences, PortError>;
}
