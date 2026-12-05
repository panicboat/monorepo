use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};
use domain::media::values::MediaId;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileRecord {
    pub id: ProfileId,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_media_id: Option<MediaId>,
    pub is_private: bool,
    pub role_code: i32,
    pub industry: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleProfileRecord {
    pub id: ProfileId,
    pub account: AccountId,
    pub username: Option<String>,
    pub display_name: Option<String>,
}

#[async_trait]
pub trait ProfileRepository: Send + Sync {
    async fn visible_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError>;
    async fn visible_role_of(&self, profile: ProfileId) -> Result<Option<Role>, PortError>;
    async fn account_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError>;
    async fn visible_locked_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError>;
    async fn visible_records(&self, ids: &[ProfileId]) -> Result<Vec<ProfileRecord>, PortError>;
    async fn visible_profile(
        &self,
        profile: ProfileId,
    ) -> Result<Option<VisibleProfileRecord>, PortError>;
    async fn visible_ids_of_account(&self, account: AccountId)
    -> Result<Vec<ProfileId>, PortError>;
}
