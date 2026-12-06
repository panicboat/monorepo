use std::sync::atomic::Ordering;

use application::profile::ports::ProfileRecord;
use application::profile::use_cases::VisibleProfile;

use crate::profile::support::{
    ACCOUNT, Fixture, PROFILE, SECOND_PROFILE, UNKNOWN_PROFILE, account, profile, record,
};

#[tokio::test]
async fn get_visible_profile_reads_the_account_and_names() {
    let fx = Fixture::new();
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            username: Some("yuna".to_string()),
            display_name: Some("ゆな".to_string()),
            ..record(PROFILE)
        },
    );

    let found = fx
        .get_visible_profile()
        .call(profile(PROFILE))
        .await
        .unwrap();

    assert_eq!(
        found,
        Some(VisibleProfile {
            id: profile(PROFILE),
            account: account(ACCOUNT),
            username: Some("yuna".to_string()),
            display_name: Some("ゆな".to_string()),
        })
    );
}

#[tokio::test]
async fn get_visible_profile_finds_nothing_for_hidden_or_unknown_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(SECOND_PROFILE));
    fx.profiles.hide_profile(profile(SECOND_PROFILE));
    let use_case = fx.get_visible_profile();

    for id in [SECOND_PROFILE, UNKNOWN_PROFILE] {
        assert_eq!(use_case.call(profile(id)).await.unwrap(), None, "{id}");
    }
}

#[tokio::test]
async fn get_visible_profile_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_visible_profile()
        .call(profile(PROFILE))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
