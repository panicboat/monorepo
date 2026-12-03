use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;
use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use domain::review::entities::Review;
use domain::review::values::ReviewId;
use serde::Serialize;
use serde_json::{Map, Value};
use uuid::Uuid;

pub(super) struct ActivityPosition {
    pub(super) last_activity_at: DateTime<Utc>,
    pub(super) id: Uuid,
}

pub(super) struct OccurredPosition {
    pub(super) last_occurred_on: NaiveDate,
    pub(super) created_at: DateTime<Utc>,
    pub(super) id: Uuid,
}

// Field order is the key order of Ruby's cursors, so a struct is serialized rather than a JSON map, which sorts keys.
#[derive(Serialize)]
struct ActivityKeys {
    last_activity_at: String,
    id: String,
}

#[derive(Serialize)]
struct OccurredKeys {
    last_occurred_on: String,
    created_at: String,
    id: String,
}

fn timestamp(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Micros, true)
}

fn encode(keys: &impl Serialize) -> Cursor {
    let json = serde_json::to_vec(keys).expect("string fields always serialize");
    Cursor::new(URL_SAFE_NO_PAD_INDIFFERENT.encode(json))
}

pub(super) fn activity_cursor(review: &Review) -> Cursor {
    encode(&ActivityKeys {
        last_activity_at: timestamp(review.last_activity_at),
        id: review.id.to_string(),
    })
}

pub(super) fn occurred_cursor(review: &Review) -> Cursor {
    encode(&OccurredKeys {
        last_occurred_on: review.last_occurred_on.format("%Y-%m-%d").to_string(),
        created_at: timestamp(review.created_at),
        id: review.id.to_string(),
    })
}

fn decode(cursor: &Cursor) -> Option<Map<String, Value>> {
    let bytes = URL_SAFE_NO_PAD_INDIFFERENT.decode(cursor.as_str()).ok()?;
    match serde_json::from_slice(&bytes).ok()? {
        Value::Object(keys) => Some(keys),
        _ => None,
    }
}

fn text<'a>(keys: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    keys.get(key)?.as_str()
}

fn time(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

// Lists compare the id against a uuid column, so an id that is not a UUID would be a database error.
fn id(value: &str) -> Option<Uuid> {
    ReviewId::parse(value).map(|id| id.as_uuid())
}

// FALLBACK: A broken cursor or one of the other order reads as the first page, as Ruby's does.
pub(super) fn activity_position(cursor: Option<&Cursor>) -> Option<ActivityPosition> {
    let keys = decode(cursor?)?;
    Some(ActivityPosition {
        last_activity_at: time(text(&keys, "last_activity_at")?)?,
        id: id(text(&keys, "id")?)?,
    })
}

// FALLBACK: A broken cursor or one of the other order reads as the first page, as Ruby's does.
pub(super) fn occurred_position(cursor: Option<&Cursor>) -> Option<OccurredPosition> {
    let keys = decode(cursor?)?;
    Some(OccurredPosition {
        last_occurred_on: NaiveDate::parse_from_str(text(&keys, "last_occurred_on")?, "%Y-%m-%d")
            .ok()?,
        created_at: time(text(&keys, "created_at")?)?,
        id: id(text(&keys, "id")?)?,
    })
}
