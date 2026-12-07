use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;
use application::messaging::use_cases::MarkReadError;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, OUTSIDER, now, profile, thread_id};

#[tokio::test]
async fn mark_read_stores_the_last_read_message_for_the_viewer_only() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let message = fx.seed_message(&thread, CAST, "hello", 1);

    fx.mark_read()
        .call(
            &thread.id.to_string(),
            profile(GUEST),
            &message.id.to_string(),
        )
        .await
        .unwrap();

    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(GUEST)),
        Some(Some(message.id))
    );
    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(CAST)),
        None
    );
}

#[tokio::test]
async fn mark_read_leaves_only_the_later_messages_unread() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "one", 3);
    let read = fx.seed_message(&thread, CAST, "two", 2);
    fx.seed_message(&thread, CAST, "three", 1);
    let id = thread.id.to_string();

    fx.mark_read()
        .call(&id, profile(GUEST), &read.id.to_string())
        .await
        .unwrap();

    let detail = fx.get_thread().call(&id, profile(GUEST)).await.unwrap();
    assert_eq!(detail.view.unread_count, 1);
}

#[tokio::test]
async fn mark_read_works_from_either_seat() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let message = fx.seed_message(&thread, GUEST, "hello", 1);

    fx.mark_read()
        .call(
            &thread.id.to_string(),
            profile(CAST),
            &message.id.to_string(),
        )
        .await
        .unwrap();

    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(CAST)),
        Some(Some(message.id))
    );
}

#[tokio::test]
async fn mark_read_with_no_message_clears_the_read_position() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let message = fx.seed_message(&thread, CAST, "hello", 1);
    fx.messaging
        .seed_read_state(thread.id, profile(GUEST), Some(message.id));

    fx.mark_read()
        .call(&thread.id.to_string(), profile(GUEST), "")
        .await
        .unwrap();

    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(GUEST)),
        Some(None)
    );
}

#[tokio::test]
async fn mark_read_rejects_a_message_that_is_not_in_the_thread() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let other_thread = fx.seed_thread(GUEST, OTHER);
    let elsewhere = fx.seed_message(&other_thread, OTHER, "hi", 1);
    let mark_read = fx.mark_read();
    let id = thread.id.to_string();

    for message in [
        elsewhere.id.to_string(),
        thread_id(1).to_string(),
        "not-a-message-id".to_string(),
    ] {
        let error = mark_read
            .call(&id, profile(GUEST), &message)
            .await
            .unwrap_err();

        assert!(
            matches!(error, MarkReadError::MessageNotInThread),
            "{message}"
        );
        assert_eq!(error.to_string(), "message is not in the thread");
    }
    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(GUEST)),
        None
    );
}

#[tokio::test]
async fn mark_read_fails_with_thread_not_found_for_an_unknown_or_unreadable_thread() {
    let fx = Fixture::populated();
    let mark_read = fx.mark_read();

    for thread in [thread_id(1).to_string(), "not-a-thread-id".to_string()] {
        let error = mark_read
            .call(&thread, profile(GUEST), "")
            .await
            .unwrap_err();

        assert!(matches!(error, MarkReadError::ThreadNotFound), "{thread}");
        assert_eq!(error.to_string(), "thread not found");
    }
}

#[tokio::test]
async fn mark_read_fails_with_forbidden_for_a_viewer_who_is_not_a_participant() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let message = fx.seed_message(&thread, CAST, "hello", 1);

    let error = fx
        .mark_read()
        .call(
            &thread.id.to_string(),
            profile(OUTSIDER),
            &message.id.to_string(),
        )
        .await
        .unwrap_err();

    assert!(matches!(error, MarkReadError::Forbidden));
    assert_eq!(error.to_string(), "viewer is not a thread participant");
    assert_eq!(
        fx.messaging.stored_read_state(thread.id, profile(OUTSIDER)),
        None
    );
}

#[tokio::test]
async fn mark_read_fails_with_forbidden_for_a_purged_seat() {
    let fx = Fixture::populated();
    let thread = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: None,
        profile_b: Some(profile(GUEST)),
        last_message_at: None,
        created_at: now(),
    });

    let error = fx
        .mark_read()
        .call(&thread.id.to_string(), profile(OTHER), "")
        .await
        .unwrap_err();

    assert!(matches!(error, MarkReadError::Forbidden));
}

#[tokio::test]
async fn mark_read_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .mark_read()
        .call(&thread.id.to_string(), profile(GUEST), "")
        .await
        .unwrap_err();

    assert!(matches!(error, MarkReadError::Port(_)));
}
