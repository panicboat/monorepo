use std::sync::atomic::Ordering;

use crate::notifications::support::{ACTOR, Fixture, RECIPIENT, SIBLING, now, profile};

#[tokio::test]
async fn mark_all_read_marks_every_unread_row_and_counts_them() {
    let fx = Fixture::new();
    let already_read = fx.notify(ACTOR, 3);
    fx.mark_read()
        .call(profile(RECIPIENT), &already_read.id.to_string())
        .await
        .unwrap();
    let first = fx.notify(ACTOR, 2);
    let second = fx.notify(ACTOR, 1);

    let marked = fx.mark_all_read().call(profile(RECIPIENT)).await.unwrap();

    assert_eq!(marked, 2);
    for notification in [first, second] {
        assert_eq!(
            fx.notifications.stored(notification.id).unwrap().read_at,
            Some(now())
        );
    }
}

#[tokio::test]
async fn mark_all_read_counts_nothing_for_another_recipient() {
    let fx = Fixture::new();
    fx.notify(ACTOR, 1);

    let marked = fx.mark_all_read().call(profile(SIBLING)).await.unwrap();

    assert_eq!(marked, 0);
}

#[tokio::test]
async fn mark_all_read_fails_with_port_when_the_update_fails() {
    let fx = Fixture::new();
    fx.notifications.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .mark_all_read()
        .call(profile(RECIPIENT))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
