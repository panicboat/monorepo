use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, OUTSIDER, now, profile, thread_id};

#[tokio::test]
async fn get_total_unread_count_sums_the_unread_messages_across_the_threads() {
    let fx = Fixture::populated();
    let with_cast = fx.seed_thread(GUEST, CAST);
    let with_other = fx.seed_thread(GUEST, OTHER);
    fx.seed_message(&with_cast, CAST, "hello", 2);
    fx.seed_message(&with_other, OTHER, "hi", 1);

    let total = fx
        .get_total_unread_count()
        .call(profile(GUEST))
        .await
        .unwrap();

    assert_eq!(total, 2);
}

#[tokio::test]
async fn get_total_unread_count_does_not_count_own_or_read_messages() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, GUEST, "mine", 3);
    let read = fx.seed_message(&thread, CAST, "read", 2);
    fx.seed_message(&thread, CAST, "unread", 1);
    fx.messaging
        .seed_read_state(thread.id, profile(GUEST), Some(read.id));

    let total = fx
        .get_total_unread_count()
        .call(profile(GUEST))
        .await
        .unwrap();

    assert_eq!(total, 1);
}

#[tokio::test]
async fn get_total_unread_count_does_not_count_the_messages_of_a_sender_who_is_not_visible() {
    let fx = Fixture::populated();
    let with_cast = fx.seed_thread(GUEST, CAST);
    let with_other = fx.seed_thread(GUEST, OTHER);
    fx.seed_message(&with_cast, CAST, "hello", 2);
    fx.seed_message(&with_other, OTHER, "hi", 1);
    fx.hide_profile(OTHER);

    let total = fx
        .get_total_unread_count()
        .call(profile(GUEST))
        .await
        .unwrap();

    assert_eq!(total, 1);
}

#[tokio::test]
async fn get_total_unread_count_does_not_count_the_messages_left_by_a_purged_profile() {
    let fx = Fixture::populated();
    let with_cast = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&with_cast, CAST, "hello", 2);
    let purged = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: Some(profile(GUEST)),
        profile_b: None,
        last_message_at: None,
        created_at: now(),
    });
    fx.seed_purged_message(&purged, "left behind", 1);

    let total = fx
        .get_total_unread_count()
        .call(profile(GUEST))
        .await
        .unwrap();

    assert_eq!(total, 1);
}

#[tokio::test]
async fn get_total_unread_count_ignores_the_threads_of_others() {
    let fx = Fixture::populated();
    let others = fx.seed_thread(CAST, OTHER);
    fx.seed_message(&others, CAST, "hello", 1);

    let total = fx
        .get_total_unread_count()
        .call(profile(OUTSIDER))
        .await
        .unwrap();

    assert_eq!(total, 0);
}

#[tokio::test]
async fn get_total_unread_count_is_0_when_the_viewer_has_no_thread() {
    let fx = Fixture::populated();

    let total = fx
        .get_total_unread_count()
        .call(profile(GUEST))
        .await
        .unwrap();

    assert_eq!(total, 0);
}

#[tokio::test]
async fn get_total_unread_count_fails_with_port_when_a_lookup_fails() {
    let fx = Fixture::populated();
    fx.seed_thread(GUEST, CAST);
    let get_total_unread_count = fx.get_total_unread_count();

    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    let visible_lookup = get_total_unread_count.call(profile(GUEST)).await;
    fx.profile.profiles.erroring.store(false, Ordering::SeqCst);
    fx.messaging.erroring.store(true, Ordering::SeqCst);
    let repository = get_total_unread_count.call(profile(GUEST)).await;

    assert_eq!(
        visible_lookup.unwrap_err().to_string(),
        "the connection closed"
    );
    assert_eq!(repository.unwrap_err().to_string(), "the connection closed");
}
