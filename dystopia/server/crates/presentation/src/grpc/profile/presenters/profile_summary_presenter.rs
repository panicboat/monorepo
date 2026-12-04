use application::profile::use_cases::ProfileSummary;

use crate::grpc::stub::profile::v1 as pb;

pub struct ProfileSummaryPresenter;

impl ProfileSummaryPresenter {
    pub fn summary(summary: &ProfileSummary) -> pb::ProfileSummary {
        pb::ProfileSummary {
            profile_id: summary.profile_id.to_string(),
            username: summary.username.clone(),
            display_name: summary.display_name.clone(),
            avatar_url: summary.avatar_url.clone(),
            is_private: summary.is_private,
            role: summary.role,
            industry: summary.industry.clone(),
        }
    }
}
