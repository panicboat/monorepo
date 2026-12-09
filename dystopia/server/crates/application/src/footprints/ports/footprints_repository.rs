use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::footprints::values::VisitId;
use domain::profile::values::ProfileId;

use crate::shared::{Cursor, Listed, PortError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub id: VisitId,
    pub visitor: ProfileId,
    pub visited: ProfileId,
    pub last_visited_at: DateTime<Utc>,
    pub visit_count: i32,
}

#[async_trait]
pub trait FootprintsRepository: Send + Sync {
    async fn upsert_visit(
        &self,
        visitor: ProfileId,
        visited: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<(), PortError>;
    async fn list_for_visited(
        &self,
        visited: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
        excluded_visitors: &[ProfileId],
    ) -> Result<Vec<Listed<Visit>>, PortError>;
    async fn unread_visitor_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError>;
    async fn last_read_at(&self, profile: ProfileId) -> Result<Option<DateTime<Utc>>, PortError>;
    async fn mark_read(&self, profile: ProfileId, now: DateTime<Utc>) -> Result<(), PortError>;
}
