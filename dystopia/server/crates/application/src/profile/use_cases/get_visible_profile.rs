use std::sync::Arc;

use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

use crate::profile::ports::{ProfileRepository, VisibleProfileRecord};
use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleProfile {
    pub id: ProfileId,
    pub account: AccountId,
    pub username: Option<String>,
    pub display_name: Option<String>,
}

impl From<VisibleProfileRecord> for VisibleProfile {
    fn from(record: VisibleProfileRecord) -> VisibleProfile {
        VisibleProfile {
            id: record.id,
            account: record.account,
            username: record.username,
            display_name: record.display_name,
        }
    }
}

pub struct GetVisibleProfile {
    repository: Arc<dyn ProfileRepository>,
}

impl GetVisibleProfile {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> GetVisibleProfile {
        GetVisibleProfile { repository }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<Option<VisibleProfile>, PortError> {
        Ok(self
            .repository
            .visible_profile(profile)
            .await?
            .map(VisibleProfile::from))
    }
}
