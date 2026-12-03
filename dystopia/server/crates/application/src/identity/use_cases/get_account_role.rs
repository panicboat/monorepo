use std::sync::Arc;

use domain::identity::values::{AccountId, Role};

use crate::identity::ports::AccountRepository;
use crate::shared::PortError;

pub struct GetAccountRole {
    repository: Arc<dyn AccountRepository>,
}

impl GetAccountRole {
    pub fn new(repository: Arc<dyn AccountRepository>) -> GetAccountRole {
        GetAccountRole { repository }
    }

    pub async fn call(&self, account: AccountId) -> Result<Option<Role>, PortError> {
        self.repository.role_of(account).await
    }
}
