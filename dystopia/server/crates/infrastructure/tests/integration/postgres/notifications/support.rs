use application::notifications::ports::Notification;
use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use domain::identity::values::AccountId;
use domain::notifications::values::{NotificationId, NotificationType};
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
    cleanup.track_notification_profile(id);
    ProfileId::new(id)
}

pub fn new_account() -> AccountId {
    AccountId::new(Uuid::now_v7())
}

pub fn endpoint() -> String {
    format!("https://fcm.googleapis.com/fcm/send/{}", Uuid::now_v7())
}

pub fn notification(
    recipient: ProfileId,
    latest_actor: ProfileId,
    latest_event_at: DateTime<Utc>,
) -> Notification {
    Notification {
        id: NotificationId::new(Uuid::now_v7()),
        recipient,
        kind: NotificationType::Like,
        target_resource_id: Uuid::now_v7().to_string(),
        actor_count: 1,
        latest_actor,
        latest_event_at,
        read_at: None,
        target_post_id: None,
    }
}

pub fn encode(json: &str) -> Cursor {
    Cursor::new(URL_SAFE_NO_PAD.encode(json))
}

pub fn decode(cursor: &Cursor) -> String {
    String::from_utf8(URL_SAFE_NO_PAD.decode(cursor.as_str()).unwrap()).unwrap()
}
