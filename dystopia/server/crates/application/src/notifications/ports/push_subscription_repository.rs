use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSubscription {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub account: AccountId,
    pub profile: ProfileId,
}

#[async_trait]
pub trait PushSubscriptionRepository: Send + Sync {
    async fn upsert(
        &self,
        account: AccountId,
        profile: ProfileId,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        now: DateTime<Utc>,
    ) -> Result<(), PortError>;
    async fn list_by_profile(&self, profile: ProfileId)
    -> Result<Vec<PushSubscription>, PortError>;
    async fn profile_counts_by_endpoint(
        &self,
        profiles: &[ProfileId],
        endpoints: &[String],
    ) -> Result<HashMap<String, i64>, PortError>;
    async fn subscribed(&self, profile: ProfileId, endpoint: &str) -> Result<bool, PortError>;
    async fn delete_for_profile(&self, profile: ProfileId, endpoint: &str)
    -> Result<(), PortError>;
    async fn release_endpoint(&self, account: AccountId, endpoint: &str) -> Result<(), PortError>;
    async fn delete_by_endpoint(&self, endpoint: &str) -> Result<(), PortError>;
}
