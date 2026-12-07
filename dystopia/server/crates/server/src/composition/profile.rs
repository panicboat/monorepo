use std::sync::Arc;

use application::profile::use_cases::{
    GetVisibleProfile, GetVisibleRole, ListAccountVisibleProfileIds, ListLockedProfileIds,
    ListVisibleProfileIds, ResolveCaller, SameAccount, SummarizeProfiles,
};
use infrastructure::postgres::profile::{PgCallerProfiles, PgProfileRepository};
use sqlx::PgPool;

use super::media::MediaUseCases;

pub struct ProfileUseCases {
    pub resolve_caller: Arc<ResolveCaller>,
    pub get_visible_profile: Arc<GetVisibleProfile>,
    pub get_visible_role: Arc<GetVisibleRole>,
    pub list_account_visible_profile_ids: Arc<ListAccountVisibleProfileIds>,
    pub same_account: Arc<SameAccount>,
    pub list_visible_profile_ids: Arc<ListVisibleProfileIds>,
    pub list_locked_profile_ids: Arc<ListLockedProfileIds>,
    pub summarize_profiles: Arc<SummarizeProfiles>,
}

pub fn use_cases(pool: &PgPool, media: &MediaUseCases) -> ProfileUseCases {
    let callers = Arc::new(PgCallerProfiles::new(pool.clone()));
    let profiles = Arc::new(PgProfileRepository::new(pool.clone()));
    ProfileUseCases {
        resolve_caller: Arc::new(ResolveCaller::new(callers)),
        get_visible_profile: Arc::new(GetVisibleProfile::new(profiles.clone())),
        get_visible_role: Arc::new(GetVisibleRole::new(profiles.clone())),
        list_account_visible_profile_ids: Arc::new(ListAccountVisibleProfileIds::new(
            profiles.clone(),
        )),
        same_account: Arc::new(SameAccount::new(profiles.clone())),
        list_visible_profile_ids: Arc::new(ListVisibleProfileIds::new(profiles.clone())),
        list_locked_profile_ids: Arc::new(ListLockedProfileIds::new(profiles.clone())),
        summarize_profiles: Arc::new(SummarizeProfiles::new(
            profiles,
            media.get_media_files.clone(),
        )),
    }
}
