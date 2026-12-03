use std::sync::atomic::Ordering;

use application::profile::ports::ProfileRecord;
use application::profile::use_cases::ProfileSummary;
use domain::media::values::MediaId;

use crate::profile::support::{
    ACCOUNT, Fixture, OTHER_PROFILE, PROFILE, SECOND_PROFILE, UNKNOWN_PROFILE, account, profile,
    record, stored_media,
};

#[tokio::test]
async fn summarize_profiles_fills_avatar_url_from_media_files() {
    let fx = Fixture::new();
    let avatar = MediaId::generate();
    fx.media.insert(stored_media(avatar));
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            username: Some("alice".to_string()),
            display_name: Some("Alice".to_string()),
            avatar_media_id: Some(avatar),
            is_private: true,
            role_code: 2,
            industry: Some("cabaret".to_string()),
            ..record(PROFILE)
        },
    );

    let summaries = fx
        .summarize_profiles()
        .call(&[profile(PROFILE)])
        .await
        .unwrap();

    assert_eq!(summaries.len(), 1);
    assert_eq!(
        summaries[&profile(PROFILE)],
        ProfileSummary {
            profile_id: profile(PROFILE),
            username: "alice".to_string(),
            display_name: "Alice".to_string(),
            avatar_url: format!("http://localhost:3000/uploads/media/image/{avatar}.png"),
            is_private: true,
            role: 2,
            industry: "cabaret".to_string(),
        }
    );
}

#[tokio::test]
async fn summarize_profiles_omits_invisible_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.add(account(ACCOUNT), record(SECOND_PROFILE));
    fx.profiles.hide_profile(profile(SECOND_PROFILE));

    let summaries = fx
        .summarize_profiles()
        .call(&[
            profile(PROFILE),
            profile(SECOND_PROFILE),
            profile(UNKNOWN_PROFILE),
        ])
        .await
        .unwrap();

    assert_eq!(
        summaries.keys().copied().collect::<Vec<_>>(),
        vec![profile(PROFILE)]
    );
}

#[tokio::test]
async fn summarize_profiles_uses_empty_text_for_missing_values() {
    let fx = Fixture::new();
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            role_code: 0,
            ..record(PROFILE)
        },
    );

    let summaries = fx
        .summarize_profiles()
        .call(&[profile(PROFILE)])
        .await
        .unwrap();

    assert_eq!(
        summaries[&profile(PROFILE)],
        ProfileSummary {
            profile_id: profile(PROFILE),
            username: String::new(),
            display_name: String::new(),
            avatar_url: String::new(),
            is_private: false,
            role: 0,
            industry: String::new(),
        }
    );
}

#[tokio::test]
async fn summarize_profiles_has_an_empty_avatar_url_when_the_media_is_missing() {
    let fx = Fixture::new();
    let with_avatar = MediaId::generate();
    let missing_avatar = MediaId::generate();
    fx.media.insert(stored_media(with_avatar));
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            avatar_media_id: Some(with_avatar),
            ..record(PROFILE)
        },
    );
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            avatar_media_id: Some(missing_avatar),
            ..record(SECOND_PROFILE)
        },
    );
    fx.profiles.add(account(ACCOUNT), record(OTHER_PROFILE));

    let summaries = fx
        .summarize_profiles()
        .call(&[
            profile(PROFILE),
            profile(SECOND_PROFILE),
            profile(OTHER_PROFILE),
        ])
        .await
        .unwrap();

    assert_eq!(
        summaries[&profile(PROFILE)].avatar_url,
        format!("http://localhost:3000/uploads/media/image/{with_avatar}.png")
    );
    assert_eq!(summaries[&profile(SECOND_PROFILE)].avatar_url, "");
    assert_eq!(summaries[&profile(OTHER_PROFILE)].avatar_url, "");
}

#[tokio::test]
async fn summarize_profiles_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let summaries = fx.summarize_profiles().call(&[]).await.unwrap();

    assert!(summaries.is_empty());
}

#[tokio::test]
async fn summarize_profiles_fails_with_port_when_the_profiles_cannot_be_read() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .summarize_profiles()
        .call(&[profile(PROFILE)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn summarize_profiles_fails_with_port_when_the_avatars_cannot_be_read() {
    let fx = Fixture::new();
    let avatar = MediaId::generate();
    fx.media.insert(stored_media(avatar));
    fx.media.erroring_finds.store(true, Ordering::SeqCst);
    fx.profiles.add(
        account(ACCOUNT),
        ProfileRecord {
            avatar_media_id: Some(avatar),
            ..record(PROFILE)
        },
    );

    let error = fx
        .summarize_profiles()
        .call(&[profile(PROFILE)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
