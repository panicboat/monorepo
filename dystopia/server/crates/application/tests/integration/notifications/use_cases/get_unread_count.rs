use std::sync::atomic::Ordering;

use crate::notifications::support::{
    ACTOR, ACTOR_ACCOUNT, Fixture, RECIPIENT, SECOND_ACTOR, profile,
};

fn fixture_with_two_actors() -> Fixture {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    fx.add_profile(ACTOR_ACCOUNT, SECOND_ACTOR, "mio", "みお");
    fx.notify(ACTOR, 1);
    fx.notify(SECOND_ACTOR, 2);
    fx
}

#[tokio::test]
async fn get_unread_count_counts_the_unread_rows() {
    let fx = fixture_with_two_actors();

    let count = fx
        .get_unread_count()
        .call(profile(RECIPIENT))
        .await
        .unwrap();

    assert_eq!(count, 2);
}

#[tokio::test]
async fn get_unread_count_does_not_count_the_rows_of_a_hidden_actor() {
    let fx = fixture_with_two_actors();
    fx.hide_profile(SECOND_ACTOR);

    let count = fx
        .get_unread_count()
        .call(profile(RECIPIENT))
        .await
        .unwrap();

    assert_eq!(count, 1);
}

#[tokio::test]
async fn get_unread_count_does_not_count_the_rows_already_read() {
    let fx = fixture_with_two_actors();
    fx.mark_all_read().call(profile(RECIPIENT)).await.unwrap();

    let count = fx
        .get_unread_count()
        .call(profile(RECIPIENT))
        .await
        .unwrap();

    assert_eq!(count, 0);
}

#[tokio::test]
async fn get_unread_count_returns_zero_without_notifications() {
    let fx = Fixture::new();

    let count = fx
        .get_unread_count()
        .call(profile(RECIPIENT))
        .await
        .unwrap();

    assert_eq!(count, 0);
}

#[tokio::test]
async fn get_unread_count_fails_with_port_when_the_lookup_fails() {
    let fx = fixture_with_two_actors();
    fx.notifications.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_unread_count()
        .call(profile(RECIPIENT))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
