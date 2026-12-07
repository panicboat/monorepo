use application::messaging::ports::{Message, Thread};
use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use domain::messaging::values::{MessageId, ThreadId, ThreadPair};
use domain::profile::values::ProfileId;
use testing::shared::postgres::Cleanup;
use uuid::Uuid;

pub fn at(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .with_timezone(&Utc)
}

pub fn profile(cleanup: &Cleanup) -> ProfileId {
    let id = Uuid::now_v7();
    cleanup.track_messaging_profile(id);
    ProfileId::new(id)
}

pub fn thread(
    a: ProfileId,
    b: ProfileId,
    last_message_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
) -> Thread {
    let pair = ThreadPair::new(a, b);
    Thread {
        id: ThreadId::generate(),
        profile_a: Some(pair.profile_a()),
        profile_b: Some(pair.profile_b()),
        last_message_at,
        created_at,
    }
}

pub fn orphaned_thread(
    viewer: ProfileId,
    viewer_is_a: bool,
    last_message_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
) -> Thread {
    let (profile_a, profile_b) = if viewer_is_a {
        (Some(viewer), None)
    } else {
        (None, Some(viewer))
    };
    Thread {
        id: ThreadId::generate(),
        profile_a,
        profile_b,
        last_message_at,
        created_at,
    }
}

pub fn message(thread: ThreadId, sender: Option<ProfileId>, created_at: DateTime<Utc>) -> Message {
    Message {
        id: MessageId::generate(),
        thread_id: thread,
        sender,
        content: "hello".to_string(),
        created_at,
    }
}

pub fn encode(json: &str) -> Cursor {
    Cursor::new(URL_SAFE_NO_PAD.encode(json))
}

pub fn decode(cursor: &Cursor) -> String {
    String::from_utf8(URL_SAFE_NO_PAD.decode(cursor.as_str()).unwrap()).unwrap()
}
