use application::messaging::ports::{Message, Thread};
use application::messaging::use_cases::{
    MessagePage, ThreadDetail, ThreadPage, ThreadSendRestriction, ThreadView,
};
use application::profile::use_cases::ProfileSummary;
use application::shared::Cursor;
use chrono::{TimeZone, Utc};
use domain::messaging::values::{MessageId, ThreadId};
use domain::profile::values::ProfileId;
use presentation::grpc::messaging::presenters::MessagingPresenter;
use presentation::grpc::stub::messaging::v1 as pb;
use presentation::grpc::stub::profile::v1 as profile_pb;

const THREAD: &str = "0190a000-0000-7000-8000-0000000002a1";
const MESSAGE: &str = "0190a000-0000-7000-8000-0000000003a1";
const OTHER_MESSAGE: &str = "0190a000-0000-7000-8000-0000000003a2";
const VIEWER: &str = "0190a000-0000-7000-8000-000000000081";
const COUNTERPART: &str = "0190a000-0000-7000-8000-000000000082";

fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

fn message(id: &str, sender: Option<&str>) -> Message {
    Message {
        id: MessageId::parse(id).unwrap(),
        thread_id: ThreadId::parse(THREAD).unwrap(),
        sender: sender.map(profile),
        content: "hello".to_string(),
        created_at: Utc.timestamp_opt(1_764_925_200, 123_456_000).unwrap(),
    }
}

fn thread(last_message_at: Option<i64>) -> Thread {
    Thread {
        id: ThreadId::parse(THREAD).unwrap(),
        profile_a: Some(profile(VIEWER)),
        profile_b: Some(profile(COUNTERPART)),
        last_message_at: last_message_at.map(|seconds| Utc.timestamp_opt(seconds, 0).unwrap()),
        created_at: Utc.timestamp_opt(1_764_920_000, 0).unwrap(),
    }
}

fn counterpart() -> ProfileSummary {
    ProfileSummary {
        profile_id: profile(COUNTERPART),
        username: "counterpart".to_string(),
        display_name: "Counterpart".to_string(),
        avatar_url: "https://cdn.test/c.jpg".to_string(),
        is_private: true,
        role: 2,
        industry: "bar".to_string(),
    }
}

fn view(
    counterpart: Option<ProfileSummary>,
    hidden_sender: Option<ProfileId>,
    last_message: Option<Message>,
    unread_count: i32,
) -> ThreadView {
    ThreadView {
        thread: thread(Some(1_764_925_200)),
        counterpart,
        hidden_sender,
        last_message,
        unread_count,
    }
}

#[test]
fn presents_a_message_with_its_sender_and_time() {
    let presented = MessagingPresenter::message(&message(MESSAGE, Some(COUNTERPART)), None);

    assert_eq!(
        presented,
        pb::Message {
            id: MESSAGE.to_string(),
            thread_id: THREAD.to_string(),
            sender_profile_id: COUNTERPART.to_string(),
            content: "hello".to_string(),
            created_at: Some(prost_types::Timestamp {
                seconds: 1_764_925_200,
                nanos: 123_456_000,
            }),
        }
    );
}

#[test]
fn presents_a_purged_sender_as_an_empty_id() {
    let presented = MessagingPresenter::message(&message(MESSAGE, None), None);

    assert_eq!(presented.sender_profile_id, "");
}

#[test]
fn blanks_only_the_hidden_sender() {
    let hidden = Some(profile(COUNTERPART));

    let blanked = MessagingPresenter::message(&message(MESSAGE, Some(COUNTERPART)), hidden);
    let kept = MessagingPresenter::message(&message(MESSAGE, Some(VIEWER)), hidden);

    assert_eq!(blanked.sender_profile_id, "");
    assert_eq!(kept.sender_profile_id, VIEWER);
}

#[test]
fn presents_a_sent_message_with_its_thread_id() {
    let presented = MessagingPresenter::sent(&message(MESSAGE, Some(VIEWER)));

    assert_eq!(presented.thread_id, THREAD);
    assert_eq!(presented.message.unwrap().id, MESSAGE);
}

#[test]
fn presents_a_thread_with_its_counterpart_last_message_and_unread_count() {
    let presented = MessagingPresenter::thread(&view(
        Some(counterpart()),
        None,
        Some(message(MESSAGE, Some(COUNTERPART))),
        3,
    ));

    assert_eq!(
        presented,
        pb::Thread {
            id: THREAD.to_string(),
            counterpart: Some(profile_pb::ProfileSummary {
                profile_id: COUNTERPART.to_string(),
                username: "counterpart".to_string(),
                display_name: "Counterpart".to_string(),
                avatar_url: "https://cdn.test/c.jpg".to_string(),
                is_private: true,
                role: 2,
                industry: "bar".to_string(),
            }),
            last_message: Some(MessagingPresenter::message(
                &message(MESSAGE, Some(COUNTERPART)),
                None
            )),
            unread_count: 3,
            last_message_at: Some(prost_types::Timestamp {
                seconds: 1_764_925_200,
                nanos: 0,
            }),
        }
    );
}

#[test]
fn presents_a_thread_without_a_counterpart_a_message_or_a_time() {
    let empty = ThreadView {
        thread: thread(None),
        counterpart: None,
        hidden_sender: None,
        last_message: None,
        unread_count: 0,
    };

    let presented = MessagingPresenter::thread(&empty);

    assert_eq!(presented.counterpart, None);
    assert_eq!(presented.last_message, None);
    assert_eq!(presented.last_message_at, None);
    assert_eq!(presented.unread_count, 0);
}

#[test]
fn blanks_the_hidden_sender_of_the_last_message() {
    let hidden = view(
        None,
        Some(profile(COUNTERPART)),
        Some(message(MESSAGE, Some(COUNTERPART))),
        0,
    );

    let presented = MessagingPresenter::thread(&hidden);

    assert_eq!(presented.last_message.unwrap().sender_profile_id, "");
}

#[test]
fn presents_a_page_of_threads_with_or_without_a_next_cursor() {
    let page = |next_cursor: Option<Cursor>| ThreadPage {
        threads: vec![view(Some(counterpart()), None, None, 1)],
        next_cursor,
        has_more: true,
        total_unread_count: 7,
    };

    let last = MessagingPresenter::threads(&page(None));
    let more = MessagingPresenter::threads(&page(Some(Cursor::new("next".to_string()))));

    assert_eq!(last.threads.len(), 1);
    assert_eq!(last.next_cursor, "");
    assert!(last.has_more);
    assert_eq!(last.total_unread_count, 7);
    assert_eq!(more.next_cursor, "next");
}

#[test]
fn presents_a_page_of_messages_blanking_the_hidden_sender() {
    let page = MessagePage {
        messages: vec![
            message(MESSAGE, Some(COUNTERPART)),
            message(OTHER_MESSAGE, Some(VIEWER)),
        ],
        next_cursor: Some(Cursor::new("next".to_string())),
        has_more: true,
        hidden_sender: Some(profile(COUNTERPART)),
    };

    let presented = MessagingPresenter::messages(&page);

    let senders: Vec<_> = presented
        .messages
        .iter()
        .map(|message| message.sender_profile_id.as_str())
        .collect();
    assert_eq!(senders, vec!["", VIEWER]);
    assert_eq!(presented.next_cursor, "next");
    assert!(presented.has_more);
}

#[test]
fn maps_each_send_restriction_like_ruby() {
    let cases = [
        (None, pb::SendRestriction::None),
        (
            Some(ThreadSendRestriction::FollowRequired),
            pb::SendRestriction::FollowRequired,
        ),
        (
            Some(ThreadSendRestriction::Blocked),
            pb::SendRestriction::Blocked,
        ),
        (
            Some(ThreadSendRestriction::CounterpartUnavailable),
            pb::SendRestriction::CounterpartUnavailable,
        ),
    ];

    for (restriction, expected) in cases {
        let detail = ThreadDetail {
            view: view(Some(counterpart()), None, None, 0),
            send_restriction: restriction,
        };

        let presented = MessagingPresenter::detail(&detail);

        assert_eq!(
            presented.send_restriction, expected as i32,
            "{restriction:?}"
        );
        assert_eq!(presented.thread.unwrap().id, THREAD);
    }
}
