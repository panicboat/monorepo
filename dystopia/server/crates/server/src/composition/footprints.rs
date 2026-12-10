use std::sync::Arc;

use application::footprints::use_cases::{GetUnreadCount, ListFootprints, MarkRead, RecordVisit};
use infrastructure::postgres::footprints::PgFootprintsRepository;
use infrastructure::system::SystemClock;
use presentation::grpc::footprints::handlers::FootprintsHandler;
use presentation::grpc::stub::footprints::v1::footprints_service_server::FootprintsServiceServer;
use sqlx::PgPool;

use super::notifications::NotificationsUseCases;
use super::profile::ProfileUseCases;
use super::social::SocialUseCases;

pub struct FootprintsUseCases {
    pub record_visit: RecordVisit,
    pub list_footprints: ListFootprints,
    pub get_unread_count: GetUnreadCount,
    pub mark_read: MarkRead,
}

pub fn use_cases(
    pool: &PgPool,
    profile: &ProfileUseCases,
    social: &SocialUseCases,
    notifications: &NotificationsUseCases,
) -> FootprintsUseCases {
    let footprints = Arc::new(PgFootprintsRepository::new(pool.clone()));
    let clock = Arc::new(SystemClock);
    FootprintsUseCases {
        record_visit: RecordVisit::new(
            footprints.clone(),
            social.list_blocked_profile_ids.clone(),
            notifications.get_preferences.clone(),
            profile.get_visible_profile.clone(),
            clock.clone(),
        ),
        list_footprints: ListFootprints::new(
            footprints.clone(),
            social.list_blocked_profile_ids.clone(),
            profile.list_visible_profile_ids.clone(),
            profile.summarize_profiles.clone(),
        ),
        get_unread_count: GetUnreadCount::new(
            footprints.clone(),
            profile.list_visible_profile_ids.clone(),
            social.list_blocked_profile_ids.clone(),
        ),
        mark_read: MarkRead::new(footprints, clock),
    }
}

pub fn service(footprints: FootprintsUseCases) -> FootprintsServiceServer<FootprintsHandler> {
    FootprintsServiceServer::new(FootprintsHandler::new(
        footprints.record_visit,
        footprints.list_footprints,
        footprints.get_unread_count,
        footprints.mark_read,
    ))
}
