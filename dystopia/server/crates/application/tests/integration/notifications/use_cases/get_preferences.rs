use std::sync::atomic::Ordering;

use domain::notifications::values::Preferences;

use crate::notifications::support::{Fixture, RECIPIENT, profile};

#[tokio::test]
async fn get_preferences_returns_the_defaults_for_a_profile_without_a_row() {
    let fx = Fixture::new();

    let preferences = fx.get_preferences().call(profile(RECIPIENT)).await.unwrap();

    assert_eq!(preferences, Preferences::default());
}

#[tokio::test]
async fn get_preferences_returns_the_stored_row() {
    let fx = Fixture::new();
    let stored = Preferences {
        like: false,
        footprints_record_my_visits: false,
        ..Preferences::default()
    };
    fx.preferences.insert(profile(RECIPIENT), stored);

    let preferences = fx.get_preferences().call(profile(RECIPIENT)).await.unwrap();

    assert_eq!(preferences, stored);
}

#[tokio::test]
async fn get_preferences_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.preferences.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_preferences()
        .call(profile(RECIPIENT))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
