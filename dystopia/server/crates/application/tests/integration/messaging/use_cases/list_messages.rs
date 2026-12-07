use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;
use application::messaging::use_cases::ListMessagesError;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, OUTSIDER, now, profile, thread_id};

#[tokio::test]
async fn list_messages_returns_the_newest_first_and_continues_after_the_cursor() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let oldest = fx.seed_message(&thread, CAST, "one", 3);
    let middle = fx.seed_message(&thread, GUEST, "two", 2);
    let newest = fx.seed_message(&thread, CAST, "three", 1);
    let list_messages = fx.list_messages();
    let id = thread.id.to_string();

    let first = list_messages
        .call(&id, profile(GUEST), 2, None)
        .await
        .unwrap();
    let second = list_messages
        .call(&id, profile(GUEST), 2, first.next_cursor.clone())
        .await
        .unwrap();

    assert_eq!(first.messages, vec![newest, middle]);
    assert!(first.has_more);
    assert!(first.next_cursor.is_some());
    assert_eq!(second.messages, vec![oldest]);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, None);
}

#[tokio::test]
async fn list_messages_lists_the_thread_for_either_participant() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "hello", 1);
    let list_messages = fx.list_messages();
    let id = thread.id.to_string();

    let as_guest = list_messages
        .call(&id, profile(GUEST), 0, None)
        .await
        .unwrap();
    let as_cast = list_messages
        .call(&id, profile(CAST), 0, None)
        .await
        .unwrap();

    assert_eq!(as_guest.messages.len(), 1);
    assert_eq!(as_cast.messages, as_guest.messages);
    assert_eq!(as_guest.hidden_sender, None);
}

#[tokio::test]
async fn list_messages_uses_50_for_no_limit_and_caps_the_limit_at_100() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    for minutes_ago in 0..101 {
        fx.seed_message(&thread, CAST, "hello", minutes_ago);
    }
    let list_messages = fx.list_messages();
    let id = thread.id.to_string();

    let by_default = list_messages
        .call(&id, profile(GUEST), 0, None)
        .await
        .unwrap();
    let capped = list_messages
        .call(&id, profile(GUEST), 1000, None)
        .await
        .unwrap();
    let requested = list_messages
        .call(&id, profile(GUEST), 7, None)
        .await
        .unwrap();

    assert_eq!(by_default.messages.len(), 50);
    assert!(by_default.has_more);
    assert_eq!(capped.messages.len(), 100);
    assert!(capped.has_more);
    assert_eq!(requested.messages.len(), 7);
}

#[tokio::test]
async fn list_messages_names_the_counterpart_to_hide_when_it_is_not_visible() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "hello", 1);
    fx.hide_profile(CAST);

    let page = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(GUEST), 0, None)
        .await
        .unwrap();

    assert_eq!(page.hidden_sender, Some(profile(CAST)));
    assert_eq!(page.messages.len(), 1);
}

#[tokio::test]
async fn list_messages_hides_no_one_for_a_purged_counterpart() {
    let fx = Fixture::populated();
    let thread = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: Some(profile(GUEST)),
        profile_b: None,
        last_message_at: None,
        created_at: now(),
    });
    fx.seed_purged_message(&thread, "left behind", 1);

    let page = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(GUEST), 0, None)
        .await
        .unwrap();

    assert_eq!(page.hidden_sender, None);
    assert_eq!(page.messages.len(), 1);
}

#[tokio::test]
async fn list_messages_fails_with_thread_not_found_for_an_unknown_or_unreadable_thread() {
    let fx = Fixture::populated();
    let list_messages = fx.list_messages();

    for thread in [thread_id(1).to_string(), "not-a-thread-id".to_string()] {
        let error = list_messages
            .call(&thread, profile(GUEST), 0, None)
            .await
            .unwrap_err();

        assert!(
            matches!(error, ListMessagesError::ThreadNotFound),
            "{thread}"
        );
        assert_eq!(error.to_string(), "thread not found");
    }
}

#[tokio::test]
async fn list_messages_fails_with_forbidden_for_a_viewer_who_is_not_a_participant() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "hello", 1);

    let error = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(OUTSIDER), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListMessagesError::Forbidden));
    assert_eq!(error.to_string(), "viewer is not a thread participant");
}

#[tokio::test]
async fn list_messages_fails_with_forbidden_for_a_purged_seat() {
    let fx = Fixture::populated();
    let thread = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: None,
        profile_b: Some(profile(GUEST)),
        last_message_at: None,
        created_at: now(),
    });

    let error = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(OTHER), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListMessagesError::Forbidden));
}

#[tokio::test]
async fn list_messages_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(GUEST), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListMessagesError::Port(_)));
}

#[tokio::test]
async fn list_messages_fails_with_port_when_the_profile_lookup_fails() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_messages()
        .call(&thread.id.to_string(), profile(GUEST), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListMessagesError::Port(_)));
}
