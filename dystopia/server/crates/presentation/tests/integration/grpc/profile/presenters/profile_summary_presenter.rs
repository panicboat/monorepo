use application::profile::use_cases::ProfileSummary;
use domain::profile::values::ProfileId;
use presentation::grpc::profile::presenters::ProfileSummaryPresenter;
use presentation::grpc::stub::profile::v1 as pb;

const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";

#[test]
fn presents_every_field_of_the_summary() {
    let summary = ProfileSummary {
        profile_id: ProfileId::parse(PROFILE).unwrap(),
        username: "cast_one".to_string(),
        display_name: "Cast One".to_string(),
        avatar_url: "https://cdn.example/avatar.png".to_string(),
        is_private: true,
        role: 2,
        industry: "delivery".to_string(),
    };

    assert_eq!(
        ProfileSummaryPresenter::summary(&summary),
        pb::ProfileSummary {
            profile_id: PROFILE.to_string(),
            username: "cast_one".to_string(),
            display_name: "Cast One".to_string(),
            avatar_url: "https://cdn.example/avatar.png".to_string(),
            is_private: true,
            role: 2,
            industry: "delivery".to_string(),
        }
    );
}
