use std::io::Write;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;

use crate::grpc::shared::timestamp::iso8601_seconds;

pub struct AccessLogEntry {
    pub time: DateTime<Utc>,
    pub request_id: String,
    pub method: String,
    pub service: String,
    pub account_id: Option<String>,
    pub profile_id: Option<String>,
    pub duration_ms: f64,
    pub error: Option<(String, String)>,
}

// Structs, not a serde_json map: the map sorts keys, Ruby writes them in insertion order.
#[derive(Serialize)]
struct Envelope<'a> {
    progname: &'a str,
    severity: &'a str,
    time: String,
    message: &'a str,
}

#[derive(Serialize)]
struct Line<'a> {
    time: String,
    request_id: &'a str,
    method: &'a str,
    service: &'a str,
    account_id: Option<&'a str>,
    profile_id: Option<&'a str>,
    duration_ms: f64,
    status: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_class: Option<&'a str>,
}

impl AccessLogEntry {
    // Not a bare JSON line: the CloudWatch query shared with the monolith reads the logger envelope.
    pub fn to_json_line(&self, logged_at: DateTime<Utc>) -> String {
        let message = self.message_json();
        let envelope = Envelope {
            progname: "dystopia-server",
            severity: if self.error.is_some() {
                "ERROR"
            } else {
                "INFO"
            },
            time: logged_at.to_rfc3339_opts(SecondsFormat::Secs, true),
            message: &message,
        };
        serde_json::to_string(&envelope).expect("an access log envelope serializes")
    }

    fn message_json(&self) -> String {
        let line = Line {
            time: iso8601_seconds(self.time),
            request_id: &self.request_id,
            method: &self.method,
            service: &self.service,
            account_id: self.account_id.as_deref(),
            profile_id: self.profile_id.as_deref(),
            duration_ms: (self.duration_ms * 100.0).round() / 100.0,
            status: if self.error.is_some() { "ERROR" } else { "OK" },
            error: self.error.as_ref().map(|(message, _)| message.as_str()),
            error_class: self.error.as_ref().map(|(_, class)| class.as_str()),
        };
        serde_json::to_string(&line).expect("an access log line serializes")
    }

    pub fn emit(&self) {
        let line = self.to_json_line(Utc::now());
        // SILENT: a closed stdout must not fail the request being logged.
        let _ = writeln!(std::io::stdout().lock(), "{line}");
    }
}
