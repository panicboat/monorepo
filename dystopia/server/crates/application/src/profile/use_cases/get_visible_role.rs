use std::sync::Arc;

use domain::identity::values::Role;
use domain::profile::values::ProfileId;

use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

pub struct GetVisibleRole {
    repository: Arc<dyn ProfileRepository>,
}

impl GetVisibleRole {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> GetVisibleRole {
        GetVisibleRole { repository }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<Option<Role>, PortError> {
        self.repository.visible_role_of(profile).await
    }
}
