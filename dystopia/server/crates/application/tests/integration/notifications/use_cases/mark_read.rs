use std::sync::atomic::Ordering;

use crate::notifications::support::{
    ACTOR, ACTOR_ACCOUNT, Fixture, RECIPIENT, SIBLING, now, profile,
};

#[tokio::test]
async fn mark_read_marks_the_notification_of_the_recipient() {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    let notification = fx.notify(ACTOR, 1);

    fx.mark_read()
        .call(profile(RECIPIENT), &notification.id.to_string())
        .await
        .unwrap();

    let stored = fx.notifications.stored(notification.id).unwrap();
    assert_eq!(stored.read_at, Some(now()));
}

#[tokio::test]
async fn mark_read_leaves_the_notification_of_another_recipient() {
    let fx = Fixture::new();
    let notification = fx.notify(ACTOR, 1);

    fx.mark_read()
        .call(profile(SIBLING), &notification.id.to_string())
        .await
        .unwrap();

    let stored = fx.notifications.stored(notification.id).unwrap();
    assert_eq!(stored.read_at, None);
}

#[tokio::test]
async fn mark_read_does_nothing_for_an_unreadable_id() {
    let fx = Fixture::new();
    let notification = fx.notify(ACTOR, 1);
    fx.notifications.erroring.store(true, Ordering::SeqCst);

    let result = fx.mark_read().call(profile(RECIPIENT), "not-a-uuid").await;

    assert!(result.is_ok());
    fx.notifications.erroring.store(false, Ordering::SeqCst);
    assert_eq!(
        fx.notifications.stored(notification.id).unwrap().read_at,
        None
    );
}

#[tokio::test]
async fn mark_read_fails_with_port_when_the_update_fails() {
    let fx = Fixture::new();
    let notification = fx.notify(ACTOR, 1);
    fx.notifications.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .mark_read()
        .call(profile(RECIPIENT), &notification.id.to_string())
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
