use std::sync::atomic::Ordering;

use domain::notifications::values::Preferences;

use crate::notifications::support::{Fixture, RECIPIENT, SIBLING, profile};

fn without_like() -> Preferences {
    Preferences {
        like: false,
        ..Preferences::default()
    }
}

#[tokio::test]
async fn update_preferences_stores_the_preferences_of_a_profile_that_has_none() {
    let fx = Fixture::new();

    let saved = fx
        .update_preferences()
        .call(profile(RECIPIENT), without_like())
        .await
        .unwrap();

    assert_eq!(saved, without_like());
    assert_eq!(
        fx.get_preferences().call(profile(RECIPIENT)).await.unwrap(),
        without_like()
    );
}

#[tokio::test]
async fn update_preferences_replaces_every_preference_when_saved_again() {
    let fx = Fixture::new();
    let update = fx.update_preferences();
    update
        .call(profile(RECIPIENT), without_like())
        .await
        .unwrap();
    let changed = Preferences {
        comment: false,
        like: true,
        reply: false,
        follow: false,
        mention: false,
        quote: false,
        message: false,
        footprint_unread_badge: false,
        footprints_record_my_visits: false,
    };

    let saved = update.call(profile(RECIPIENT), changed).await.unwrap();

    assert_eq!(saved, changed);
    assert_eq!(
        fx.get_preferences().call(profile(RECIPIENT)).await.unwrap(),
        changed
    );
}

#[tokio::test]
async fn update_preferences_keeps_the_preferences_of_another_profile() {
    let fx = Fixture::new();
    let update = fx.update_preferences();
    let without_follow = Preferences {
        follow: false,
        ..Preferences::default()
    };
    update.call(profile(SIBLING), without_follow).await.unwrap();

    update
        .call(profile(RECIPIENT), without_like())
        .await
        .unwrap();

    assert_eq!(
        fx.get_preferences().call(profile(SIBLING)).await.unwrap(),
        without_follow
    );
}

#[tokio::test]
async fn update_preferences_fails_with_port_when_the_write_fails() {
    let fx = Fixture::new();
    fx.preferences.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .update_preferences()
        .call(profile(RECIPIENT), without_like())
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
