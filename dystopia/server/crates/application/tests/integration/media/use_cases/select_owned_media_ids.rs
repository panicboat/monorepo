use std::sync::atomic::Ordering;

use domain::media::values::MediaId;

use crate::media::support::{Fixture, OTHER_PROFILE, legacy_media, profile};

#[tokio::test]
async fn select_owned_media_ids_returns_only_the_ids_the_profile_uploaded() {
    let fx = Fixture::new();
    let owned = MediaId::generate();
    let others = MediaId::generate();
    let unowned = MediaId::generate();
    let missing = MediaId::generate();
    fx.repository.insert(legacy_media(owned, Some(fx.profile)));
    fx.repository
        .insert(legacy_media(others, Some(profile(OTHER_PROFILE))));
    fx.repository.insert(legacy_media(unowned, None));

    let ids = fx
        .select_owned_media_ids()
        .call(fx.profile, &[owned, others, unowned, missing])
        .await
        .unwrap();

    assert_eq!(ids, vec![owned]);
}

#[tokio::test]
async fn select_owned_media_ids_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.repository
        .erroring_owned_ids
        .store(true, Ordering::SeqCst);

    let ids = fx
        .select_owned_media_ids()
        .call(fx.profile, &[])
        .await
        .unwrap();

    assert!(ids.is_empty());
}

#[tokio::test]
async fn select_owned_media_ids_fails_with_port_when_the_lookup_errors() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.repository
        .insert(legacy_media(media_id, Some(fx.profile)));
    fx.repository
        .erroring_owned_ids
        .store(true, Ordering::SeqCst);

    let error = fx
        .select_owned_media_ids()
        .call(fx.profile, &[media_id])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
