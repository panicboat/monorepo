use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[async_trait]
pub trait CallerProfiles: Send + Sync {
    async fn only_visible_of(&self, account: AccountId) -> Result<Option<ProfileId>, PortError>;
    async fn visible_owner_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError>;
}
