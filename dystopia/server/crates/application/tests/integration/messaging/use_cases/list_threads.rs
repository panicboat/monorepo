use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;
use application::messaging::use_cases::ListThreadsError;
use chrono::Duration;
use domain::messaging::values::ThreadId;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, OUTSIDER, now, profile, thread_id};

#[tokio::test]
async fn list_threads_walks_every_thread_one_page_at_a_time_including_the_ones_without_a_message() {
    let fx = Fixture::populated();
    let newer = fx.seed_thread_as(
        thread_id(1),
        GUEST,
        CAST,
        Some(now() - Duration::minutes(1)),
    );
    let older = fx.seed_thread_as(
        thread_id(2),
        GUEST,
        OTHER,
        Some(now() - Duration::minutes(2)),
    );
    let empty = fx.seed_thread_as(thread_id(3), GUEST, OUTSIDER, None);
    let list_threads = fx.list_threads();

    let mut ids = Vec::new();
    let mut cursor = None;
    for _ in 0..5 {
        let page = list_threads.call(profile(GUEST), 1, cursor).await.unwrap();
        ids.extend(page.threads.iter().map(|view| view.thread.id));
        if !page.has_more {
            assert_eq!(page.next_cursor, None);
            break;
        }
        cursor = page.next_cursor;
        assert!(cursor.is_some());
    }

    assert_eq!(ids, vec![newer.id, older.id, empty.id]);
}

#[tokio::test]
async fn list_threads_returns_the_counterpart_last_message_and_unread_count_of_each_thread() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread_as(thread_id(1), GUEST, CAST, Some(now()));
    fx.seed_message(&thread, CAST, "one", 2);
    let last = fx.seed_message(&thread, CAST, "two", 1);

    let page = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap();

    assert_eq!(page.threads.len(), 1);
    let view = &page.threads[0];
    assert_eq!(view.thread, thread);
    assert_eq!(
        view.counterpart
            .as_ref()
            .map(|counterpart| counterpart.username.as_str()),
        Some("rin")
    );
    assert_eq!(view.hidden_sender, None);
    assert_eq!(view.last_message, Some(last));
    assert_eq!(view.unread_count, 2);
    assert_eq!(page.total_unread_count, 2);
    assert!(!page.has_more);
}

#[tokio::test]
async fn list_threads_counts_a_hidden_counterparts_message_in_neither_the_total_nor_its_thread() {
    let fx = Fixture::populated();
    let visible = fx.seed_thread_as(
        thread_id(1),
        GUEST,
        CAST,
        Some(now() - Duration::minutes(1)),
    );
    let hidden = fx.seed_thread_as(
        thread_id(2),
        GUEST,
        OTHER,
        Some(now() - Duration::minutes(2)),
    );
    fx.seed_message(&visible, CAST, "hello", 1);
    let hidden_message = fx.seed_message(&hidden, OTHER, "hi", 2);
    fx.hide_profile(OTHER);

    let page = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap();

    let unread: Vec<i32> = page.threads.iter().map(|view| view.unread_count).collect();
    assert_eq!(unread, vec![1, 0]);
    assert_eq!(page.total_unread_count, 1);
    assert_eq!(page.threads[1].counterpart, None);
    assert_eq!(page.threads[1].hidden_sender, Some(profile(OTHER)));
    assert_eq!(page.threads[1].last_message, Some(hidden_message));
}

#[tokio::test]
async fn list_threads_keeps_a_thread_whose_counterpart_was_purged() {
    let fx = Fixture::populated();
    let purged = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: None,
        profile_b: Some(profile(GUEST)),
        last_message_at: Some(now()),
        created_at: now(),
    });
    fx.seed_purged_message(&purged, "left behind", 1);

    let page = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap();

    assert_eq!(page.threads.len(), 1);
    assert_eq!(page.threads[0].counterpart, None);
    assert_eq!(page.threads[0].hidden_sender, None);
    assert_eq!(page.threads[0].unread_count, 0);
    assert_eq!(page.total_unread_count, 0);
}

#[tokio::test]
async fn list_threads_returns_only_the_threads_of_the_viewer() {
    let fx = Fixture::populated();
    fx.seed_thread(CAST, OTHER);
    let own = fx.seed_thread(GUEST, OTHER);

    let page = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap();

    assert_eq!(
        page.threads
            .into_iter()
            .map(|view| view.thread)
            .collect::<Vec<_>>(),
        vec![own]
    );
}

#[tokio::test]
async fn list_threads_uses_20_for_no_limit_and_caps_the_limit_at_50() {
    let fx = Fixture::populated();
    for number in 0..51 {
        fx.seed_thread_as(thread_id(number), GUEST, CAST, None);
    }
    let list_threads = fx.list_threads();

    let by_default = list_threads.call(profile(GUEST), 0, None).await.unwrap();
    let capped = list_threads.call(profile(GUEST), 1000, None).await.unwrap();
    let requested = list_threads.call(profile(GUEST), 7, None).await.unwrap();

    assert_eq!(by_default.threads.len(), 20);
    assert!(by_default.has_more);
    assert_eq!(capped.threads.len(), 50);
    assert!(capped.has_more);
    assert_eq!(requested.threads.len(), 7);
}

#[tokio::test]
async fn list_threads_continues_after_the_cursor_without_repeating_a_thread() {
    let fx = Fixture::populated();
    for number in 0..5 {
        fx.seed_thread_as(thread_id(number), GUEST, CAST, None);
    }
    let list_threads = fx.list_threads();

    let first = list_threads.call(profile(GUEST), 3, None).await.unwrap();
    let second = list_threads
        .call(profile(GUEST), 3, first.next_cursor.clone())
        .await
        .unwrap();

    let ids: Vec<ThreadId> = first
        .threads
        .iter()
        .chain(&second.threads)
        .map(|view| view.thread.id)
        .collect();
    let expected: Vec<ThreadId> = (0..5).rev().map(thread_id).collect();
    assert_eq!(ids, expected);
    assert!(first.has_more);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, None);
}

#[tokio::test]
async fn list_threads_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListThreadsError::Port(_)));
}

#[tokio::test]
async fn list_threads_fails_with_port_when_the_profile_lookup_fails() {
    let fx = Fixture::populated();
    fx.seed_thread(GUEST, CAST);
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_threads()
        .call(profile(GUEST), 0, None)
        .await
        .unwrap_err();

    assert!(matches!(error, ListThreadsError::Port(_)));
}
