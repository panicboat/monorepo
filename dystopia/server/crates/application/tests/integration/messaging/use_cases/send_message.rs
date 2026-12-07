use std::sync::atomic::Ordering;

use application::messaging::ports::Thread;
use application::messaging::use_cases::{SendMessageError, SendMessageInput};
use application::notifications::ports::{DeliveryOutcome, Urgency};
use domain::notifications::policies::PushMessage;

use crate::messaging::support::{
    CAST, CAST_ACCOUNT, Fixture, GUEST, GUEST_ACCOUNT, OTHER, OUTSIDER, UNKNOWN, endpoint, now,
    profile, thread_id,
};

fn message(sender: &str, content: &str) -> SendMessageInput {
    SendMessageInput {
        sender: profile(sender),
        content: content.to_string(),
        thread_id: None,
        recipient: None,
    }
}

fn to(sender: &str, recipient: &str, content: &str) -> SendMessageInput {
    SendMessageInput {
        recipient: Some(recipient.to_string()),
        ..message(sender, content)
    }
}

fn through(sender: &str, thread: &str, content: &str) -> SendMessageInput {
    SendMessageInput {
        thread_id: Some(thread.to_string()),
        ..message(sender, content)
    }
}

#[tokio::test]
async fn send_message_stores_the_message_in_the_thread_of_the_pair() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));

    let sent = fx.send_message().call(to(GUEST, CAST, "hi")).await.unwrap();

    assert_eq!(sent.sender, Some(profile(GUEST)));
    assert_eq!(sent.content, "hi");
    assert_eq!(sent.created_at, now());
    let thread = fx.messaging.stored_thread(sent.thread_id).unwrap();
    assert_eq!(thread.profile_a, Some(profile(GUEST)));
    assert_eq!(thread.profile_b, Some(profile(CAST)));
    assert_eq!(thread.last_message_at, Some(now()));
    assert_eq!(fx.messaging.stored_messages(thread.id), vec![sent]);
}

#[tokio::test]
async fn send_message_reuses_the_thread_in_both_directions() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    let send_message = fx.send_message();

    let first = send_message.call(to(GUEST, CAST, "hi")).await.unwrap();
    let reply = send_message.call(to(CAST, GUEST, "hello")).await.unwrap();

    assert_eq!(reply.thread_id, first.thread_id);
    assert_eq!(fx.threads_of(GUEST).await.len(), 1);
}

#[tokio::test]
async fn send_message_stores_the_content_without_trimming() {
    let fx = Fixture::populated();

    let sent = fx
        .send_message()
        .call(to(CAST, GUEST, "  hi\n"))
        .await
        .unwrap();

    assert_eq!(sent.content, "  hi\n");
}

#[tokio::test]
async fn send_message_pushes_once_and_keeps_the_message_when_push_fails() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    fx.subscribe(CAST_ACCOUNT, CAST, "phone").await;
    fx.sender
        .answer(&endpoint("phone"), DeliveryOutcome::Failed);

    let sent = fx
        .send_message()
        .call(to(GUEST, CAST, "明日空いてますか？"))
        .await
        .unwrap();

    assert_eq!(
        fx.sent(),
        vec![(
            endpoint("phone"),
            PushMessage {
                title: "みか".to_string(),
                body: "明日空いてますか？".to_string(),
                url: format!(
                    "/notifications/open?profile={CAST}&to=%2Fmessages%2F{}",
                    sent.thread_id
                ),
            },
            Urgency::High
        )]
    );
    assert_eq!(fx.messaging.stored_messages(sent.thread_id), vec![sent]);
}

#[tokio::test]
async fn send_message_keeps_the_message_when_the_push_lookup_fails() {
    let fx = Fixture::populated();
    fx.subscribe(GUEST_ACCOUNT, GUEST, "phone").await;
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    let sent = fx.send_message().call(to(CAST, GUEST, "hi")).await.unwrap();

    assert!(fx.sent().is_empty());
    assert_eq!(fx.messaging.stored_messages(sent.thread_id), vec![sent]);
}

#[tokio::test]
async fn send_message_does_not_push_when_the_message_cannot_be_stored() {
    let fx = Fixture::populated();
    fx.subscribe(GUEST_ACCOUNT, GUEST, "phone").await;
    fx.messaging.insert_erroring.store(true, Ordering::SeqCst);

    let error = fx
        .send_message()
        .call(to(CAST, GUEST, "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::Port(_)));
    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_message_checks_in_ruby_order() {
    let fx = Fixture::populated();
    fx.hide_profile(OTHER);
    fx.blocks.add(profile(GUEST), profile(OTHER));
    fx.blocks.add(profile(GUEST), profile(CAST));
    let send_message = fx.send_message();

    let empty = SendMessageInput {
        thread_id: Some(thread_id(1).to_string()),
        ..message(GUEST, "　")
    };
    let thread_not_found = through(GUEST, &thread_id(1).to_string(), "hi");
    let no_recipient = message(GUEST, "hi");
    let to_self = to(GUEST, GUEST, "hi");
    let not_visible = to(GUEST, OTHER, "hi");
    let blocked = to(GUEST, CAST, "hi");
    let follow_required = to(GUEST, OUTSIDER, "hi");

    assert!(matches!(
        send_message.call(empty).await.unwrap_err(),
        SendMessageError::EmptyContent
    ));
    assert!(matches!(
        send_message.call(thread_not_found).await.unwrap_err(),
        SendMessageError::ThreadNotFound
    ));
    assert!(matches!(
        send_message.call(no_recipient).await.unwrap_err(),
        SendMessageError::RecipientUnresolved(_)
    ));
    assert!(matches!(
        send_message.call(to_self).await.unwrap_err(),
        SendMessageError::SelfMessage
    ));
    assert!(matches!(
        send_message.call(not_visible).await.unwrap_err(),
        SendMessageError::RecipientUnresolved(_)
    ));
    assert!(matches!(
        send_message.call(blocked).await.unwrap_err(),
        SendMessageError::Blocked
    ));
    assert!(matches!(
        send_message.call(follow_required).await.unwrap_err(),
        SendMessageError::FollowRequired
    ));
}

#[tokio::test]
async fn send_message_checks_self_before_whether_the_recipient_is_visible() {
    let fx = Fixture::populated();
    fx.hide_profile(GUEST);

    let error = fx
        .send_message()
        .call(to(GUEST, GUEST, "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::SelfMessage));
}

#[tokio::test]
async fn send_message_error_messages_match_the_grpc_contract() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(GUEST), profile(CAST));
    let thread = fx.seed_thread(CAST, OUTSIDER);
    let send_message = fx.send_message();

    let messages = [
        send_message.call(message(GUEST, " ")).await,
        send_message.call(message(GUEST, "hi")).await,
        send_message.call(to(GUEST, UNKNOWN, "hi")).await,
        send_message.call(to(GUEST, GUEST, "hi")).await,
        send_message.call(to(GUEST, CAST, "hi")).await,
        send_message.call(to(GUEST, OUTSIDER, "hi")).await,
        send_message
            .call(through(GUEST, &thread.id.to_string(), "hi"))
            .await,
        send_message
            .call(through(GUEST, &thread_id(1).to_string(), "hi"))
            .await,
    ]
    .map(|result| result.unwrap_err().to_string());

    assert_eq!(
        messages,
        [
            "content is required",
            "thread_id or recipient_profile_id required",
            "recipient not found",
            "sender == recipient",
            "blocked",
            "follow required",
            "sender is not a thread participant",
            "thread not found",
        ]
    );
}

#[tokio::test]
async fn send_message_rejects_content_of_only_whitespace() {
    let fx = Fixture::populated();
    let send_message = fx.send_message();

    for content in ["", "　", " \n\t　"] {
        let error = send_message
            .call(to(CAST, GUEST, content))
            .await
            .unwrap_err();

        assert!(
            matches!(error, SendMessageError::EmptyContent),
            "{content:?}"
        );
    }
    assert!(fx.threads_of(CAST).await.is_empty());
}

#[tokio::test]
async fn send_message_requires_a_thread_or_a_recipient() {
    let fx = Fixture::populated();

    let error = fx
        .send_message()
        .call(SendMessageInput {
            thread_id: Some(String::new()),
            recipient: Some(String::new()),
            ..message(CAST, "hi")
        })
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::RecipientUnresolved(_)));
}

#[tokio::test]
async fn send_message_rejects_a_recipient_that_is_not_visible_without_checking_the_restriction() {
    let fx = Fixture::populated();
    fx.hide_profile(GUEST);
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .send_message()
        .call(to(CAST, GUEST, "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::RecipientUnresolved(_)));
}

#[tokio::test]
async fn send_message_rejects_a_recipient_that_is_unknown_or_not_a_profile_id() {
    let fx = Fixture::populated();
    let send_message = fx.send_message();

    for recipient in [UNKNOWN, "not-a-profile-id"] {
        let error = send_message
            .call(to(CAST, recipient, "hi"))
            .await
            .unwrap_err();

        assert!(
            matches!(error, SendMessageError::RecipientUnresolved(_)),
            "{recipient}"
        );
    }
}

#[tokio::test]
async fn send_message_requires_an_approved_follow_from_a_guest() {
    let fx = Fixture::populated();
    fx.subscribe(CAST_ACCOUNT, CAST, "phone").await;
    let send_message = fx.send_message();

    let without_follow = send_message.call(to(GUEST, CAST, "hi")).await;
    fx.follows.add_pending(profile(GUEST), profile(CAST));
    let pending_follow = send_message.call(to(GUEST, CAST, "hi")).await;

    assert!(matches!(
        without_follow.unwrap_err(),
        SendMessageError::FollowRequired
    ));
    assert!(matches!(
        pending_follow.unwrap_err(),
        SendMessageError::FollowRequired
    ));
    assert!(fx.threads_of(GUEST).await.is_empty());
    assert!(fx.sent().is_empty());

    fx.follows.add_approved(profile(GUEST), profile(CAST));
    send_message.call(to(GUEST, CAST, "hi")).await.unwrap();

    assert_eq!(fx.sent().len(), 1);
}

#[tokio::test]
async fn send_message_lets_a_cast_send_without_a_follow() {
    let fx = Fixture::populated();

    let sent = fx.send_message().call(to(CAST, GUEST, "hi")).await;

    assert!(sent.is_ok());
}

#[tokio::test]
async fn send_message_is_blocked_in_either_direction() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(CAST), profile(GUEST));
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    fx.subscribe(CAST_ACCOUNT, CAST, "phone").await;
    fx.subscribe(GUEST_ACCOUNT, GUEST, "laptop").await;
    let send_message = fx.send_message();

    let from_the_blocked = send_message.call(to(GUEST, CAST, "hi")).await;
    let from_the_blocker = send_message.call(to(CAST, GUEST, "hi")).await;

    assert!(matches!(
        from_the_blocked.unwrap_err(),
        SendMessageError::Blocked
    ));
    assert!(matches!(
        from_the_blocker.unwrap_err(),
        SendMessageError::Blocked
    ));
    assert!(fx.threads_of(GUEST).await.is_empty());
    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_message_replies_through_a_thread_to_the_other_participant() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    fx.subscribe(GUEST_ACCOUNT, GUEST, "phone").await;
    let thread = fx.seed_thread(CAST, GUEST);

    let reply = fx
        .send_message()
        .call(through(CAST, &thread.id.to_string(), "hello"))
        .await
        .unwrap();

    assert_eq!(reply.thread_id, thread.id);
    assert_eq!(fx.messaging.stored_messages(thread.id), vec![reply]);
    assert_eq!(fx.sent().len(), 1);
}

#[tokio::test]
async fn send_message_applies_the_restriction_to_the_other_participant_of_the_thread() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(CAST, GUEST);

    let error = fx
        .send_message()
        .call(through(GUEST, &thread.id.to_string(), "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::FollowRequired));
}

#[tokio::test]
async fn send_message_prefers_the_thread_over_the_recipient() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(CAST, GUEST);

    let sent = fx
        .send_message()
        .call(SendMessageInput {
            thread_id: Some(thread.id.to_string()),
            recipient: Some(OTHER.to_string()),
            ..message(CAST, "hi")
        })
        .await
        .unwrap();

    assert_eq!(sent.thread_id, thread.id);
    assert_eq!(fx.threads_of(CAST).await.len(), 1);
}

#[tokio::test]
async fn send_message_fails_with_thread_not_found_for_an_unknown_or_unreadable_thread() {
    let fx = Fixture::populated();
    let send_message = fx.send_message();

    for thread in [thread_id(1).to_string(), "not-a-thread-id".to_string()] {
        let error = send_message
            .call(through(CAST, &thread, "hi"))
            .await
            .unwrap_err();

        assert!(
            matches!(error, SendMessageError::ThreadNotFound),
            "{thread}"
        );
    }
}

#[tokio::test]
async fn send_message_fails_with_thread_membership_for_a_profile_outside_the_thread() {
    let fx = Fixture::populated();
    let thread = fx.seed_thread(CAST, GUEST);

    let error = fx
        .send_message()
        .call(through(OUTSIDER, &thread.id.to_string(), "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::ThreadMembership));
}

#[tokio::test]
async fn send_message_treats_a_purged_counterpart_as_an_unresolved_recipient() {
    let fx = Fixture::populated();
    let purged_b = fx.messaging.seed_thread(Thread {
        id: thread_id(2),
        profile_a: Some(profile(CAST)),
        profile_b: None,
        last_message_at: None,
        created_at: now(),
    });
    let purged_a = fx.messaging.seed_thread(Thread {
        id: thread_id(3),
        profile_a: None,
        profile_b: Some(profile(CAST)),
        last_message_at: None,
        created_at: now(),
    });
    let send_message = fx.send_message();

    for thread in [purged_a, purged_b] {
        let error = send_message
            .call(through(CAST, &thread.id.to_string(), "hi"))
            .await
            .unwrap_err();

        assert!(
            matches!(error, SendMessageError::RecipientUnresolved(_)),
            "{}",
            thread.id
        );
    }
}

#[tokio::test]
async fn send_message_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    fx.subscribe(GUEST_ACCOUNT, GUEST, "phone").await;
    fx.messaging.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .send_message()
        .call(to(CAST, GUEST, "hi"))
        .await
        .unwrap_err();

    assert!(matches!(error, SendMessageError::Port(_)));
    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.sent().is_empty());
}
