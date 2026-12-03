use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};

use crate::shared::PortError;

#[async_trait]
pub trait AccountRepository: Send + Sync {
    async fn role_of(&self, account: AccountId) -> Result<Option<Role>, PortError>;
}
