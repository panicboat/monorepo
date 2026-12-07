use std::sync::atomic::Ordering;

use application::messaging::ports::{Message, Thread};
use chrono::Duration;
use domain::messaging::values::{MessageId, ThreadId};
use presentation::grpc::stub::messaging::v1 as pb;
use tonic::{Code, Status};

use crate::grpc::messaging::support::{
    Actor, CAST, GUEST, MessagingHarness, OUTSIDER, PRIVATE_CAST, UNKNOWN_MESSAGE, UNKNOWN_PROFILE,
    UNKNOWN_THREAD, now,
};
use crate::support::with_headers;

const FOLLOW_REQUIRED: &str = "follow_required";

fn reason(status: &Status) -> Option<&str> {
    status
        .metadata()
        .get("error-reason")
        .map(|value| value.to_str().unwrap())
}

impl MessagingHarness {
    async fn send(
        &self,
        actor: Actor,
        thread_id: &str,
        recipient: &str,
        content: &str,
    ) -> Result<pb::SendMessageResponse, Status> {
        let message = pb::SendMessageRequest {
            thread_id: thread_id.to_string(),
            recipient_profile_id: recipient.to_string(),
            content: content.to_string(),
        };
        let response = self
            .client()
            .send_message(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn threads(&self, actor: Actor) -> Result<pb::ListThreadsResponse, Status> {
        self.threads_page(actor, 0, "").await
    }

    async fn threads_page(
        &self,
        actor: Actor,
        limit: i32,
        cursor: &str,
    ) -> Result<pb::ListThreadsResponse, Status> {
        let message = pb::ListThreadsRequest {
            limit,
            cursor: cursor.to_string(),
        };
        let response = self
            .client()
            .list_threads(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn open(
        &self,
        actor: Actor,
        recipient: &str,
    ) -> Result<pb::GetOrCreateThreadResponse, Status> {
        let message = pb::GetOrCreateThreadRequest {
            recipient_profile_id: recipient.to_string(),
        };
        let response = self
            .client()
            .get_or_create_thread(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn thread(&self, actor: Actor, id: &str) -> Result<pb::GetThreadResponse, Status> {
        let message = pb::GetThreadRequest {
            thread_id: id.to_string(),
        };
        let response = self
            .client()
            .get_thread(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn messages(&self, actor: Actor, id: &str) -> Result<pb::ListMessagesResponse, Status> {
        self.messages_page(actor, id, 0, "").await
    }

    async fn messages_page(
        &self,
        actor: Actor,
        id: &str,
        limit: i32,
        cursor: &str,
    ) -> Result<pb::ListMessagesResponse, Status> {
        let message = pb::ListMessagesRequest {
            thread_id: id.to_string(),
            limit,
            cursor: cursor.to_string(),
        };
        let response = self
            .client()
            .list_messages(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn mark_read(
        &self,
        actor: Actor,
        thread_id: &str,
        message_id: &str,
    ) -> Result<(), Status> {
        let message = pb::MarkReadRequest {
            thread_id: thread_id.to_string(),
            message_id: message_id.to_string(),
        };
        self.client()
            .mark_read(self.as_profile(actor, message))
            .await?;
        Ok(())
    }

    async fn total_unread(&self, actor: Actor) -> Result<i32, Status> {
        let response = self
            .client()
            .get_total_unread_count(self.as_profile(actor, pb::GetTotalUnreadCountRequest {}))
            .await?;
        Ok(response.into_inner().count)
    }

    fn approve_follow(&self, follower: Actor, followee: Actor) {
        self.follows
            .add_approved(follower.profile_id(), followee.profile_id());
    }

    fn seed_thread(&self, one: Actor, other: Actor, last_message_minutes_ago: i64) -> Thread {
        let (a, b) = if one.profile < other.profile {
            (one, other)
        } else {
            (other, one)
        };
        self.messaging.seed_thread(Thread {
            id: ThreadId::generate(),
            profile_a: Some(a.profile_id()),
            profile_b: Some(b.profile_id()),
            last_message_at: Some(now() - Duration::minutes(last_message_minutes_ago)),
            created_at: now() - Duration::hours(1),
        })
    }

    fn seed_message(
        &self,
        thread: &Thread,
        sender: Actor,
        content: &str,
        minutes_ago: i64,
    ) -> Message {
        self.messaging.seed_message(Message {
            id: MessageId::generate(),
            thread_id: thread.id,
            sender: Some(sender.profile_id()),
            content: content.to_string(),
            created_at: now() - Duration::minutes(minutes_ago),
        })
    }
}

fn ordered(profiles: [&str; 2]) -> [String; 2] {
    let mut ordered = profiles.map(str::to_string);
    ordered.sort();
    ordered
}

#[tokio::test]
async fn sends_a_message_to_a_profile_and_stores_the_participants_as_an_ordered_profile_pair() {
    let harness = MessagingHarness::new();

    let sent = harness
        .send(CAST, "", GUEST.profile, "hello")
        .await
        .unwrap();

    let thread_id = ThreadId::parse(&sent.thread_id).unwrap();
    let message = sent.message.unwrap();
    assert_eq!(message.sender_profile_id, CAST.profile);
    assert_eq!(message.thread_id, sent.thread_id);
    assert_eq!(message.content, "hello");
    let stored: Vec<_> = harness
        .messaging
        .stored_messages(thread_id)
        .into_iter()
        .map(|row| (row.id.to_string(), row.sender, row.content))
        .collect();
    assert_eq!(
        stored,
        vec![(message.id, Some(CAST.profile_id()), "hello".to_string())]
    );
    let thread = harness.messaging.stored_thread(thread_id).unwrap();
    let [low, high] = ordered([CAST.profile, GUEST.profile]);
    assert_eq!(
        (
            thread.profile_a.map(|id| id.to_string()),
            thread.profile_b.map(|id| id.to_string())
        ),
        (Some(low), Some(high))
    );
}

#[tokio::test]
async fn flags_a_private_counterpart_on_the_thread_list_and_not_a_public_one() {
    let harness = MessagingHarness::new();
    harness
        .send(PRIVATE_CAST, "", GUEST.profile, "hello")
        .await
        .unwrap();

    let by_private_cast = harness.threads(PRIVATE_CAST).await.unwrap();
    let by_guest = harness.threads(GUEST).await.unwrap();

    let flags = |listed: &pb::ListThreadsResponse| -> Vec<(String, bool)> {
        listed
            .threads
            .iter()
            .map(|thread| {
                let counterpart = thread.counterpart.as_ref().unwrap();
                (counterpart.profile_id.clone(), counterpart.is_private)
            })
            .collect()
    };
    assert_eq!(
        flags(&by_private_cast),
        vec![(GUEST.profile.to_string(), false)]
    );
    assert_eq!(
        flags(&by_guest),
        vec![(PRIVATE_CAST.profile.to_string(), true)]
    );
}

#[tokio::test]
async fn shows_the_thread_to_both_participants_with_the_counterpart_and_the_unread_count() {
    let harness = MessagingHarness::new();
    let thread_id = harness
        .send(CAST, "", GUEST.profile, "one")
        .await
        .unwrap()
        .thread_id;
    harness.send(CAST, &thread_id, "", "two").await.unwrap();

    let by_cast = harness.threads(CAST).await.unwrap();
    assert_eq!(
        by_cast
            .threads
            .iter()
            .map(|thread| (
                thread.counterpart.as_ref().unwrap().profile_id.clone(),
                thread.unread_count
            ))
            .collect::<Vec<_>>(),
        vec![(GUEST.profile.to_string(), 0)]
    );
    assert_eq!(harness.total_unread(CAST).await.unwrap(), 0);

    let by_guest = harness.threads(GUEST).await.unwrap();
    assert_eq!(
        by_guest
            .threads
            .iter()
            .map(|thread| {
                let counterpart = thread.counterpart.as_ref().unwrap();
                (
                    thread.id.clone(),
                    counterpart.profile_id.clone(),
                    counterpart.role,
                    thread.unread_count,
                )
            })
            .collect::<Vec<_>>(),
        vec![(thread_id.clone(), CAST.profile.to_string(), 2, 2)]
    );
    assert_eq!(by_guest.total_unread_count, 2);
    assert_eq!(harness.total_unread(GUEST).await.unwrap(), 2);

    let messages = harness.messages(GUEST, &thread_id).await.unwrap().messages;
    assert_eq!(
        messages
            .iter()
            .map(|message| message.sender_profile_id.as_str())
            .collect::<Vec<_>>(),
        vec![CAST.profile, CAST.profile]
    );
    harness
        .mark_read(GUEST, &thread_id, &messages[0].id)
        .await
        .unwrap();
    assert_eq!(harness.total_unread(GUEST).await.unwrap(), 0);
    let read = harness
        .messaging
        .stored_read_state(ThreadId::parse(&thread_id).unwrap(), GUEST.profile_id())
        .unwrap();
    assert_eq!(read.map(|id| id.to_string()), Some(messages[0].id.clone()));
}

#[tokio::test]
async fn opens_a_thread_by_recipient_profile_and_replies_through_the_thread_id() {
    let harness = MessagingHarness::new();
    let opened = harness
        .open(CAST, GUEST.profile)
        .await
        .unwrap()
        .thread
        .unwrap();
    harness
        .send(CAST, &opened.id, "", "from cast")
        .await
        .unwrap();

    let refused = harness
        .send(GUEST, &opened.id, "", "without a follow")
        .await
        .unwrap_err();
    harness.approve_follow(GUEST, CAST);
    let reply = harness
        .send(GUEST, &opened.id, "", "from guest")
        .await
        .unwrap();

    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert_eq!(
        opened.counterpart.unwrap().profile_id,
        GUEST.profile.to_string()
    );
    assert_eq!(reply.thread_id, opened.id);
    let senders: Vec<_> = harness
        .messaging
        .stored_messages(ThreadId::parse(&opened.id).unwrap())
        .into_iter()
        .map(|row| row.sender)
        .collect();
    assert_eq!(
        senders,
        vec![Some(CAST.profile_id()), Some(GUEST.profile_id())]
    );
}

#[tokio::test]
async fn send_message_maps_follow_required_with_reason() {
    let harness = MessagingHarness::new();
    let thread_id = harness
        .send(CAST, "", GUEST.profile, "from cast")
        .await
        .unwrap()
        .thread_id;

    let by_thread = harness
        .send(GUEST, &thread_id, "", "without a follow")
        .await
        .unwrap_err();
    let by_recipient = harness
        .send(GUEST, "", CAST.profile, "without a follow")
        .await
        .unwrap_err();
    let opening = harness.open(GUEST, CAST.profile).await.unwrap_err();

    for (status, scenario) in [
        (by_thread, "by thread"),
        (by_recipient, "by recipient"),
        (opening, "opening a thread"),
    ] {
        assert_eq!(status.code(), Code::FailedPrecondition, "{scenario}");
        assert_eq!(status.message(), "follow required", "{scenario}");
        assert_eq!(reason(&status), Some(FOLLOW_REQUIRED), "{scenario}");
    }
}

#[tokio::test]
async fn requires_an_approved_follow_not_a_pending_one() {
    let harness = MessagingHarness::new();
    harness
        .follows
        .add_pending(GUEST.profile_id(), CAST.profile_id());

    let pending = harness
        .send(GUEST, "", CAST.profile, "hello")
        .await
        .unwrap_err();

    assert_eq!(pending.code(), Code::FailedPrecondition);
    assert_eq!(reason(&pending), Some(FOLLOW_REQUIRED));
}

#[tokio::test]
async fn returns_a_thread_by_id_with_its_counterpart_and_what_restricts_the_viewer_from_sending() {
    let harness = MessagingHarness::new();
    let thread_id = harness
        .send(CAST, "", GUEST.profile, "from cast")
        .await
        .unwrap()
        .thread_id;

    let by_cast = harness.thread(CAST, &thread_id).await.unwrap();
    assert_eq!(
        (
            by_cast.thread.as_ref().unwrap().id.clone(),
            by_cast.thread.unwrap().counterpart.unwrap().profile_id,
            by_cast.send_restriction
        ),
        (
            thread_id.clone(),
            GUEST.profile.to_string(),
            pb::SendRestriction::None as i32
        )
    );

    let by_guest = harness.thread(GUEST, &thread_id).await.unwrap();
    let guest_thread = by_guest.thread.unwrap();
    assert_eq!(
        (
            guest_thread.counterpart.unwrap().profile_id,
            guest_thread.unread_count,
            by_guest.send_restriction
        ),
        (
            CAST.profile.to_string(),
            1,
            pb::SendRestriction::FollowRequired as i32
        )
    );

    harness.approve_follow(GUEST, CAST);
    assert_eq!(
        harness
            .thread(GUEST, &thread_id)
            .await
            .unwrap()
            .send_restriction,
        pb::SendRestriction::None as i32
    );

    harness.blocks.add(CAST.profile_id(), GUEST.profile_id());
    assert_eq!(
        harness
            .thread(GUEST, &thread_id)
            .await
            .unwrap()
            .send_restriction,
        pb::SendRestriction::Blocked as i32
    );
}

#[tokio::test]
async fn keeps_a_non_participant_out_of_the_thread() {
    let harness = MessagingHarness::new();
    let thread_id = harness
        .send(CAST, "", GUEST.profile, "private")
        .await
        .unwrap()
        .thread_id;

    let statuses = [
        (
            harness.messages(OUTSIDER, &thread_id).await.unwrap_err(),
            "list_messages",
        ),
        (
            harness
                .mark_read(OUTSIDER, &thread_id, "")
                .await
                .unwrap_err(),
            "mark_read",
        ),
        (
            harness
                .send(OUTSIDER, &thread_id, "", "intrusion")
                .await
                .unwrap_err(),
            "send_message",
        ),
        (
            harness.thread(OUTSIDER, &thread_id).await.unwrap_err(),
            "get_thread",
        ),
    ];

    for (status, rpc) in statuses {
        assert_eq!(status.code(), Code::PermissionDenied, "{rpc}");
    }
    assert!(harness.threads(OUTSIDER).await.unwrap().threads.is_empty());
}

#[tokio::test]
async fn blanks_the_hidden_counterpart_and_its_messages_once_the_counterpart_is_not_visible() {
    let harness = MessagingHarness::new();
    let thread = harness.seed_thread(GUEST, CAST, 1);
    harness.seed_message(&thread, GUEST, "from guest", 3);
    harness.seed_message(&thread, CAST, "from cast", 1);
    harness.profiles.hide_profile(CAST.profile_id());
    let id = thread.id.to_string();

    let detail = harness.thread(GUEST, &id).await.unwrap();
    let listed = harness.threads(GUEST).await.unwrap();
    let messages = harness.messages(GUEST, &id).await.unwrap();

    let opened = detail.thread.unwrap();
    assert_eq!(opened.counterpart, None);
    assert_eq!(opened.unread_count, 0);
    assert_eq!(
        opened.last_message.unwrap().sender_profile_id,
        "",
        "the last message of the hidden counterpart"
    );
    assert_eq!(
        detail.send_restriction,
        pb::SendRestriction::CounterpartUnavailable as i32
    );
    assert_eq!(listed.threads.len(), 1);
    assert_eq!(listed.threads[0].counterpart, None);
    assert_eq!(
        messages
            .messages
            .iter()
            .map(|message| (message.content.as_str(), message.sender_profile_id.as_str()))
            .collect::<Vec<_>>(),
        vec![("from cast", ""), ("from guest", GUEST.profile)]
    );
}

#[tokio::test]
async fn pages_threads_and_messages_with_the_cursor() {
    let harness = MessagingHarness::new();
    let newest = harness.seed_thread(GUEST, CAST, 1);
    let middle = harness.seed_thread(GUEST, PRIVATE_CAST, 2);
    let oldest = harness.seed_thread(GUEST, OUTSIDER, 3);
    for (minutes_ago, content) in [(1, "newest"), (2, "middle"), (3, "oldest")] {
        harness.seed_message(&newest, CAST, content, minutes_ago);
    }

    let first = harness.threads_page(GUEST, 2, "").await.unwrap();
    let second = harness
        .threads_page(GUEST, 2, &first.next_cursor)
        .await
        .unwrap();
    let first_messages = harness
        .messages_page(GUEST, &newest.id.to_string(), 2, "")
        .await
        .unwrap();
    let second_messages = harness
        .messages_page(
            GUEST,
            &newest.id.to_string(),
            2,
            &first_messages.next_cursor,
        )
        .await
        .unwrap();

    let ids = |listed: &pb::ListThreadsResponse| -> Vec<String> {
        listed
            .threads
            .iter()
            .map(|thread| thread.id.clone())
            .collect()
    };
    let contents = |listed: &pb::ListMessagesResponse| -> Vec<String> {
        listed
            .messages
            .iter()
            .map(|message| message.content.clone())
            .collect()
    };
    assert_eq!(
        ids(&first),
        vec![newest.id.to_string(), middle.id.to_string()]
    );
    assert!(first.has_more);
    assert_eq!(ids(&second), vec![oldest.id.to_string()]);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, "");
    assert_eq!(contents(&first_messages), vec!["newest", "middle"]);
    assert!(first_messages.has_more);
    assert_eq!(contents(&second_messages), vec!["oldest"]);
    assert!(!second_messages.has_more);
    assert_eq!(second_messages.next_cursor, "");
}

#[tokio::test]
async fn clears_the_read_position_when_no_message_is_given() {
    let harness = MessagingHarness::new();
    let thread = harness.seed_thread(GUEST, CAST, 1);
    let message = harness.seed_message(&thread, CAST, "hello", 1);
    harness
        .mark_read(GUEST, &thread.id.to_string(), &message.id.to_string())
        .await
        .unwrap();

    harness
        .mark_read(GUEST, &thread.id.to_string(), "")
        .await
        .unwrap();

    assert_eq!(
        harness
            .messaging
            .stored_read_state(thread.id, GUEST.profile_id()),
        Some(None)
    );
}

#[tokio::test]
async fn refuses_every_rpc_without_a_caller() {
    let harness = MessagingHarness::new();
    let mut client = harness.client();

    let statuses = [
        (
            client
                .send_message(with_headers(pb::SendMessageRequest::default(), &[]))
                .await
                .unwrap_err(),
            "send_message",
        ),
        (
            client
                .list_threads(with_headers(pb::ListThreadsRequest::default(), &[]))
                .await
                .unwrap_err(),
            "list_threads",
        ),
        (
            client
                .get_or_create_thread(with_headers(pb::GetOrCreateThreadRequest::default(), &[]))
                .await
                .unwrap_err(),
            "get_or_create_thread",
        ),
        (
            client
                .get_thread(with_headers(pb::GetThreadRequest::default(), &[]))
                .await
                .unwrap_err(),
            "get_thread",
        ),
        (
            client
                .list_messages(with_headers(pb::ListMessagesRequest::default(), &[]))
                .await
                .unwrap_err(),
            "list_messages",
        ),
        (
            client
                .mark_read(with_headers(pb::MarkReadRequest::default(), &[]))
                .await
                .unwrap_err(),
            "mark_read",
        ),
        (
            client
                .get_total_unread_count(with_headers(
                    pb::GetTotalUnreadCountRequest::default(),
                    &[],
                ))
                .await
                .unwrap_err(),
            "get_total_unread_count",
        ),
    ];

    for (status, rpc) in statuses {
        assert_eq!(status.code(), Code::Unauthenticated, "{rpc}");
        assert_eq!(status.message(), "Authentication required", "{rpc}");
    }
}

struct Expected {
    scenario: &'static str,
    status: Status,
    code: Code,
    message: &'static str,
    reason: Option<&'static str>,
}

fn expected(
    scenario: &'static str,
    outcome: Result<impl Sized, Status>,
    code: Code,
    message: &'static str,
) -> Expected {
    Expected {
        scenario,
        status: outcome.err().expect(scenario),
        code,
        message,
        reason: None,
    }
}

impl Expected {
    fn with_reason(self, reason: &'static str) -> Expected {
        Expected {
            reason: Some(reason),
            ..self
        }
    }
}

#[tokio::test]
async fn every_use_case_error_maps_to_ruby_status() {
    let harness = MessagingHarness::new();
    let thread_id = harness
        .send(CAST, "", GUEST.profile, "from cast")
        .await
        .unwrap()
        .thread_id;
    harness.blocks.add(CAST.profile_id(), OUTSIDER.profile_id());
    let broken = MessagingHarness::new();
    broken.messaging.erroring.store(true, Ordering::SeqCst);
    let internal = "Internal error";

    let cases = vec![
        expected(
            "send: empty content",
            harness.send(CAST, "", GUEST.profile, " \u{3000}\n").await,
            Code::InvalidArgument,
            "content is required",
        ),
        expected(
            "send: neither thread nor recipient",
            harness.send(CAST, "", "", "hello").await,
            Code::InvalidArgument,
            "thread_id or recipient_profile_id required",
        ),
        expected(
            "send: recipient not found",
            harness.send(CAST, "", UNKNOWN_PROFILE, "hello").await,
            Code::InvalidArgument,
            "recipient not found",
        ),
        expected(
            "send: to oneself",
            harness.send(CAST, "", CAST.profile, "hello").await,
            Code::FailedPrecondition,
            "sender == recipient",
        ),
        expected(
            "send: follow required",
            harness.send(GUEST, "", PRIVATE_CAST.profile, "hello").await,
            Code::FailedPrecondition,
            "follow required",
        )
        .with_reason(FOLLOW_REQUIRED),
        expected(
            "send: blocked",
            harness.send(OUTSIDER, "", CAST.profile, "hello").await,
            Code::PermissionDenied,
            "blocked",
        ),
        expected(
            "send: not a participant",
            harness.send(OUTSIDER, &thread_id, "", "hello").await,
            Code::PermissionDenied,
            "sender is not a thread participant",
        ),
        expected(
            "send: thread not found",
            harness.send(CAST, UNKNOWN_THREAD, "", "hello").await,
            Code::NotFound,
            "thread not found",
        ),
        expected(
            "send: port",
            broken.send(CAST, "", GUEST.profile, "hello").await,
            Code::Internal,
            internal,
        ),
        expected(
            "list_threads: port",
            broken.threads(CAST).await,
            Code::Internal,
            internal,
        ),
        expected(
            "open: recipient required",
            harness.open(CAST, "").await,
            Code::InvalidArgument,
            "recipient_profile_id required",
        ),
        expected(
            "open: recipient not found",
            harness.open(CAST, UNKNOWN_PROFILE).await,
            Code::InvalidArgument,
            "recipient not found",
        ),
        expected(
            "open: oneself",
            harness.open(CAST, CAST.profile).await,
            Code::FailedPrecondition,
            "viewer == recipient",
        ),
        expected(
            "open: follow required",
            harness.open(GUEST, PRIVATE_CAST.profile).await,
            Code::FailedPrecondition,
            "follow required",
        )
        .with_reason(FOLLOW_REQUIRED),
        expected(
            "open: blocked",
            harness.open(OUTSIDER, CAST.profile).await,
            Code::PermissionDenied,
            "blocked",
        ),
        expected(
            "open: port",
            broken.open(CAST, GUEST.profile).await,
            Code::Internal,
            internal,
        ),
        expected(
            "get_thread: not found",
            harness.thread(CAST, UNKNOWN_THREAD).await,
            Code::NotFound,
            "thread not found",
        ),
        expected(
            "get_thread: not a participant",
            harness.thread(OUTSIDER, &thread_id).await,
            Code::PermissionDenied,
            "viewer is not a thread participant",
        ),
        expected(
            "get_thread: port",
            broken.thread(CAST, UNKNOWN_THREAD).await,
            Code::Internal,
            internal,
        ),
        expected(
            "list_messages: not found",
            harness.messages(CAST, UNKNOWN_THREAD).await,
            Code::NotFound,
            "thread not found",
        ),
        expected(
            "list_messages: not a participant",
            harness.messages(OUTSIDER, &thread_id).await,
            Code::PermissionDenied,
            "viewer is not a thread participant",
        ),
        expected(
            "list_messages: port",
            broken.messages(CAST, UNKNOWN_THREAD).await,
            Code::Internal,
            internal,
        ),
        expected(
            "mark_read: thread not found",
            harness.mark_read(CAST, UNKNOWN_THREAD, "").await,
            Code::NotFound,
            "thread not found",
        ),
        expected(
            "mark_read: not a participant",
            harness.mark_read(OUTSIDER, &thread_id, "").await,
            Code::PermissionDenied,
            "viewer is not a thread participant",
        ),
        expected(
            "mark_read: message not in the thread",
            harness.mark_read(GUEST, &thread_id, UNKNOWN_MESSAGE).await,
            Code::InvalidArgument,
            "message is not in the thread",
        ),
        expected(
            "mark_read: port",
            broken.mark_read(CAST, UNKNOWN_THREAD, "").await,
            Code::Internal,
            internal,
        ),
        expected(
            "get_total_unread_count: port",
            broken.total_unread(CAST).await,
            Code::Internal,
            internal,
        ),
    ];

    for case in cases {
        assert_eq!(case.status.code(), case.code, "{}", case.scenario);
        assert_eq!(case.status.message(), case.message, "{}", case.scenario);
        assert_eq!(reason(&case.status), case.reason, "{}", case.scenario);
    }
}
