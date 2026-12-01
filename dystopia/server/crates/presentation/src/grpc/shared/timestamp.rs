use chrono::{DateTime, SecondsFormat, Utc};

pub fn iso8601_seconds(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, false)
}
