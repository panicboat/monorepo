use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Map, Value};

pub(crate) fn timestamp(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Micros, true)
}

// Field order is the key order of Ruby's cursors, so a struct is serialized rather than a JSON map, which sorts keys.
pub(crate) fn encode(keys: &impl Serialize) -> Cursor {
    let json = serde_json::to_vec(keys).expect("string fields always serialize");
    Cursor::new(URL_SAFE_NO_PAD_INDIFFERENT.encode(json))
}

pub(crate) fn decode(cursor: &Cursor) -> Option<Map<String, Value>> {
    let bytes = URL_SAFE_NO_PAD_INDIFFERENT.decode(cursor.as_str()).ok()?;
    match serde_json::from_slice(&bytes).ok()? {
        Value::Object(keys) => Some(keys),
        _ => None,
    }
}

pub(crate) fn text<'a>(keys: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    keys.get(key)?.as_str()
}

pub(crate) fn time(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}
