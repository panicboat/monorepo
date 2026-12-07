use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;
use application::messaging::use_cases::{GetThreadError, ThreadSendRestriction};

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, OUTSIDER, now, profile, thread_id};

#[tokio::test]
async fn get_thread_returns_the_other_participant_as_the_counterpart_for_either_seat() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let last = fx.seed_message(&thread, CAST, "hello", 1);
    let get_thread = fx.get_thread();

    let as_guest = get_thread
        .call(&thread.id.to_string(), profile(GUEST))
        .await
        .unwrap();
    let as_cast = get_thread
        .call(&thread.id.to_string(), profile(CAST))
        .await
        .unwrap();

    assert_eq!(as_guest.view.thread, thread);
    assert_eq!(
        as_guest
            .view
            .counterpart
            .map(|counterpart| counterpart.username),
        Some("rin".to_string())
    );
    assert_eq!(as_guest.view.hidden_sender, None);
    assert_eq!(as_guest.view.last_message, Some(last));
    assert_eq!(
        as_cast
            .view
            .counterpart
            .map(|counterpart| counterpart.username),
        Some("mika".to_string())
    );
}

#[tokio::test]
async fn get_thread_reports_what_restricts_the_viewer_from_sending() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let id = thread.id.to_string();
    let get_thread = fx.get_thread();

    let without_follow = get_thread.call(&id, profile(GUEST)).await.unwrap();
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    let with_follow = get_thread.call(&id, profile(GUEST)).await.unwrap();
    fx.blocks.add(profile(CAST), profile(GUEST));
    let blocked = get_thread.call(&id, profile(GUEST)).await.unwrap();

    assert_eq!(
        without_follow.send_restriction,
        Some(ThreadSendRestriction::FollowRequired)
    );
    assert_eq!(with_follow.send_restriction, None);
    assert_eq!(
        blocked.send_restriction,
        Some(ThreadSendRestriction::Blocked)
    );
}

#[tokio::test]
async fn get_thread_reports_no_restriction_for_a_cast() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);

    let detail = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(CAST))
        .await
        .unwrap();

    assert_eq!(detail.send_restriction, None);
}

#[tokio::test]
async fn get_thread_hides_an_unavailable_counterpart() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    let last = fx.seed_message(&thread, CAST, "unread", 1);
    fx.hide_profile(CAST);
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let detail = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(GUEST))
        .await
        .unwrap();

    assert_eq!(detail.view.counterpart, None);
    assert_eq!(detail.view.hidden_sender, Some(profile(CAST)));
    assert_eq!(detail.view.unread_count, 0);
    assert_eq!(detail.view.last_message, Some(last));
    assert_eq!(
        detail.send_restriction,
        Some(ThreadSendRestriction::CounterpartUnavailable)
    );
}

#[tokio::test]
async fn get_thread_treats_a_purged_counterpart_as_unavailable() {
    let fx = Fixture::populated();
    let thread = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: Some(profile(GUEST)),
        profile_b: None,
        last_message_at: None,
        created_at: now(),
    });
    fx.seed_purged_message(&thread, "left behind", 1);

    let detail = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(GUEST))
        .await
        .unwrap();

    assert_eq!(detail.view.counterpart, None);
    assert_eq!(detail.view.hidden_sender, None);
    assert_eq!(detail.view.unread_count, 0);
    assert_eq!(
        detail.send_restriction,
        Some(ThreadSendRestriction::CounterpartUnavailable)
    );
}

#[tokio::test]
async fn get_thread_reports_the_unread_count_of_a_visible_counterpart_and_0_when_it_is_not_visible()
{
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "one", 2);
    fx.seed_message(&thread, CAST, "two", 1);
    let id = thread.id.to_string();
    let get_thread = fx.get_thread();

    let visible = get_thread.call(&id, profile(GUEST)).await.unwrap();
    fx.hide_profile(CAST);
    let hidden = get_thread.call(&id, profile(GUEST)).await.unwrap();

    assert_eq!(visible.view.unread_count, 2);
    assert_eq!(hidden.view.unread_count, 0);
}

#[tokio::test]
async fn get_thread_fails_with_thread_not_found_for_an_unknown_or_unreadable_thread() {
    let fx = Fixture::populated();
    let get_thread = fx.get_thread();

    for thread in [thread_id(1).to_string(), "not-a-thread-id".to_string()] {
        let error = get_thread.call(&thread, profile(GUEST)).await.unwrap_err();

        assert!(matches!(error, GetThreadError::ThreadNotFound), "{thread}");
        assert_eq!(error.to_string(), "thread not found");
    }
}

#[tokio::test]
async fn get_thread_fails_with_forbidden_for_a_viewer_who_is_not_a_participant() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);

    let error = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(OUTSIDER))
        .await
        .unwrap_err();

    assert!(matches!(error, GetThreadError::Forbidden));
    assert_eq!(error.to_string(), "viewer is not a thread participant");
}

#[tokio::test]
async fn get_thread_fails_with_forbidden_for_a_purged_seat() {
    let fx = Fixture::populated();
    let thread = fx.messaging.seed_thread(Thread {
        id: thread_id(1),
        profile_a: None,
        profile_b: Some(profile(GUEST)),
        last_message_at: None,
        created_at: now(),
    });

    let error = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(OTHER))
        .await
        .unwrap_err();

    assert!(matches!(error, GetThreadError::Forbidden));
}

#[tokio::test]
async fn get_thread_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(GUEST, CAST);
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_thread()
        .call(&thread.id.to_string(), profile(GUEST))
        .await
        .unwrap_err();

    assert!(matches!(error, GetThreadError::Port(_)));
}
