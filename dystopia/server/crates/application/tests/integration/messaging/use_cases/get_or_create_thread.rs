use std::sync::atomic::Ordering;

use application::messaging::use_cases::GetOrCreateThreadError;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, UNKNOWN, profile};

#[tokio::test]
async fn get_or_create_thread_creates_the_thread_of_the_pair() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));

    let view = fx
        .get_or_create_thread()
        .call(profile(GUEST), CAST)
        .await
        .unwrap();

    assert_eq!(view.thread.profile_a, Some(profile(GUEST)));
    assert_eq!(view.thread.profile_b, Some(profile(CAST)));
    assert_eq!(
        view.counterpart.map(|counterpart| counterpart.username),
        Some("rin".to_string())
    );
    assert_eq!(view.hidden_sender, None);
    assert_eq!(view.last_message, None);
    assert_eq!(view.unread_count, 0);
    assert_eq!(fx.threads_of(GUEST).await, vec![view.thread]);
}

#[tokio::test]
async fn get_or_create_thread_returns_the_existing_thread_with_its_last_message_and_unread_count() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    let thread = fx.seed_thread(GUEST, CAST);
    fx.seed_message(&thread, CAST, "one", 3);
    fx.seed_message(&thread, GUEST, "two", 2);
    let last = fx.seed_message(&thread, CAST, "three", 1);

    let view = fx
        .get_or_create_thread()
        .call(profile(GUEST), CAST)
        .await
        .unwrap();

    assert_eq!(view.thread, thread);
    assert_eq!(view.last_message, Some(last));
    assert_eq!(view.unread_count, 2);
    assert_eq!(fx.threads_of(GUEST).await.len(), 1);
}

#[tokio::test]
async fn get_or_create_thread_lets_a_cast_open_a_thread_without_a_follow() {
    let fx = Fixture::populated();

    let view = fx
        .get_or_create_thread()
        .call(profile(CAST), GUEST)
        .await
        .unwrap();

    assert_eq!(view.thread.profile_a, Some(profile(GUEST)));
}

#[tokio::test]
async fn get_or_create_thread_requires_a_recipient() {
    let fx = Fixture::populated();

    let error = fx
        .get_or_create_thread()
        .call(profile(GUEST), "")
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        GetOrCreateThreadError::RecipientUnresolved(_)
    ));
    assert_eq!(error.to_string(), "recipient_profile_id required");
}

#[tokio::test]
async fn get_or_create_thread_rejects_a_recipient_that_is_not_visible() {
    let fx = Fixture::populated();
    fx.hide_profile(OTHER);
    fx.blocks.erroring.store(true, Ordering::SeqCst);
    let get_or_create_thread = fx.get_or_create_thread();

    for recipient in [OTHER, UNKNOWN, "not-a-profile-id"] {
        let error = get_or_create_thread
            .call(profile(GUEST), recipient)
            .await
            .unwrap_err();

        assert!(
            matches!(error, GetOrCreateThreadError::RecipientUnresolved(_)),
            "{recipient}"
        );
        assert_eq!(error.to_string(), "recipient not found", "{recipient}");
    }
}

#[tokio::test]
async fn get_or_create_thread_rejects_opening_a_thread_with_oneself() {
    let fx = Fixture::populated();

    let error = fx
        .get_or_create_thread()
        .call(profile(GUEST), GUEST)
        .await
        .unwrap_err();

    assert!(matches!(error, GetOrCreateThreadError::SelfMessage));
    assert_eq!(error.to_string(), "viewer == recipient");
}

#[tokio::test]
async fn get_or_create_thread_requires_an_approved_follow_from_a_guest() {
    let fx = Fixture::populated();
    let get_or_create_thread = fx.get_or_create_thread();

    let without_follow = get_or_create_thread
        .call(profile(GUEST), CAST)
        .await
        .unwrap_err();
    fx.follows.add_pending(profile(GUEST), profile(CAST));
    let pending_follow = get_or_create_thread
        .call(profile(GUEST), CAST)
        .await
        .unwrap_err();

    assert!(matches!(
        without_follow,
        GetOrCreateThreadError::FollowRequired
    ));
    assert!(matches!(
        pending_follow,
        GetOrCreateThreadError::FollowRequired
    ));
    assert_eq!(without_follow.to_string(), "follow required");
    assert!(fx.threads_of(GUEST).await.is_empty());
}

#[tokio::test]
async fn get_or_create_thread_is_blocked_in_either_direction() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(CAST), profile(GUEST));
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    let get_or_create_thread = fx.get_or_create_thread();

    let from_the_blocked = get_or_create_thread
        .call(profile(GUEST), CAST)
        .await
        .unwrap_err();
    let from_the_blocker = get_or_create_thread
        .call(profile(CAST), GUEST)
        .await
        .unwrap_err();

    assert!(matches!(from_the_blocked, GetOrCreateThreadError::Blocked));
    assert!(matches!(from_the_blocker, GetOrCreateThreadError::Blocked));
    assert_eq!(from_the_blocked.to_string(), "blocked");
    assert!(fx.threads_of(GUEST).await.is_empty());
}

#[tokio::test]
async fn get_or_create_thread_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .get_or_create_thread()
        .call(profile(CAST), GUEST)
        .await
        .unwrap_err();

    assert!(matches!(error, GetOrCreateThreadError::Port(_)));
}
