use std::sync::Arc;

use domain::footprints::policies::visit_recording;
use domain::profile::values::ProfileId;

use crate::footprints::ports::FootprintsRepository;
use crate::notifications::use_cases::{GetPreferences, GetPreferencesError};
use crate::profile::use_cases::GetVisibleProfile;
use crate::shared::{Clock, PortError};
use crate::social::use_cases::ListBlockedProfileIds;

#[derive(Debug, thiserror::Error)]
pub enum RecordVisitError {
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<GetPreferencesError> for RecordVisitError {
    fn from(error: GetPreferencesError) -> RecordVisitError {
        match error {
            GetPreferencesError::Port(error) => RecordVisitError::Port(error),
        }
    }
}

pub struct RecordVisit {
    footprints: Arc<dyn FootprintsRepository>,
    blocked: Arc<ListBlockedProfileIds>,
    preferences: Arc<GetPreferences>,
    visible_profile: Arc<GetVisibleProfile>,
    clock: Arc<dyn Clock>,
}

impl RecordVisit {
    pub fn new(
        footprints: Arc<dyn FootprintsRepository>,
        blocked: Arc<ListBlockedProfileIds>,
        preferences: Arc<GetPreferences>,
        visible_profile: Arc<GetVisibleProfile>,
        clock: Arc<dyn Clock>,
    ) -> RecordVisit {
        RecordVisit {
            footprints,
            blocked,
            preferences,
            visible_profile,
            clock,
        }
    }

    pub async fn call(&self, visitor: ProfileId, visited: &str) -> Result<(), RecordVisitError> {
        let Some(visited) = ProfileId::parse(visited) else {
            return Ok(());
        };
        // Not gathered up front: a visit that an earlier rule drops must not pay for the later lookups.
        let is_self = visitor == visited;
        let blocked_either_way = !is_self && self.blocked.call(visitor).await?.contains(&visited);
        let visitor_records_visits = !is_self
            && !blocked_either_way
            && self
                .preferences
                .call(visitor)
                .await?
                .footprints_record_my_visits;
        let visited_is_visible = !is_self
            && !blocked_either_way
            && visitor_records_visits
            && self.visible_profile.call(visited).await?.is_some();
        if visit_recording::decide(
            is_self,
            blocked_either_way,
            visitor_records_visits,
            visited_is_visible,
        ) {
            self.footprints
                .upsert_visit(visitor, visited, self.clock.now())
                .await?;
        }
        Ok(())
    }
}
