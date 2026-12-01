use chrono::{DateTime, Utc};
use presentation::grpc::shared::AccessLogEntry;
use serde_json::{Value, json};

fn entry(error: Option<(&str, &str)>) -> AccessLogEntry {
    AccessLogEntry {
        time: DateTime::parse_from_rfc3339("2026-11-28T01:02:03.456Z")
            .unwrap()
            .with_timezone(&Utc),
        request_id: "req-1".to_string(),
        method: "register_media".to_string(),
        service: "media.v1.media_service".to_string(),
        account_id: Some("0190a000-0000-7000-8000-000000000001".to_string()),
        profile_id: Some("0190a000-0000-7000-8000-000000000002".to_string()),
        duration_ms: 12.3456,
        error: error.map(|(message, class)| (message.to_string(), class.to_string())),
    }
}

fn logged_at() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-11-28T01:02:04.789Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn envelope_of(entry: &AccessLogEntry) -> Value {
    serde_json::from_str(&entry.to_json_line(logged_at())).unwrap()
}

fn message_of(entry: &AccessLogEntry) -> String {
    envelope_of(entry)["message"].as_str().unwrap().to_string()
}

#[test]
fn wraps_the_line_in_the_envelope_the_ruby_logger_writes() {
    let line = entry(None).to_json_line(logged_at());

    assert!(
        line.starts_with(concat!(
            r#"{"progname":"dystopia-server","severity":"INFO","#,
            r#""time":"2026-11-28T01:02:04Z","message":"{\"time\":"#
        )),
        "{line}"
    );
    let envelope = envelope_of(&entry(None));
    assert_eq!(envelope.as_object().unwrap().len(), 4);
    assert!(envelope["message"].is_string());
}

#[test]
fn logs_an_error_with_the_error_severity() {
    let envelope = envelope_of(&entry(Some(("Invalid input", "InvalidArgument"))));

    assert_eq!(envelope["severity"], json!("ERROR"));
    assert_eq!(envelope["progname"], json!("dystopia-server"));
}

#[test]
fn writes_the_access_log_fields_ruby_writes() {
    assert_eq!(
        message_of(&entry(None)),
        concat!(
            r#"{"time":"2026-11-28T01:02:03+00:00","request_id":"req-1","method":"register_media","#,
            r#""service":"media.v1.media_service","account_id":"0190a000-0000-7000-8000-000000000001","#,
            r#""profile_id":"0190a000-0000-7000-8000-000000000002","duration_ms":12.35,"status":"OK"}"#
        )
    );

    let failed: Value = serde_json::from_str(&message_of(&entry(Some((
        "Invalid input",
        "InvalidArgument",
    )))))
    .unwrap();
    assert_eq!(failed["status"], json!("ERROR"));
    assert_eq!(failed["error"], json!("Invalid input"));
    assert_eq!(failed["error_class"], json!("InvalidArgument"));
    assert_eq!(failed["method"], json!("register_media"));
    assert_eq!(failed["duration_ms"], json!(12.35));

    let anonymous = AccessLogEntry {
        account_id: None,
        profile_id: None,
        duration_ms: 3.0,
        ..entry(None)
    };
    let message = message_of(&anonymous);
    assert!(message.contains(r#""account_id":null,"profile_id":null,"duration_ms":3.0,"#));
    let anonymous: Value = serde_json::from_str(&message).unwrap();
    assert!(anonymous.get("error").is_none());
    assert!(anonymous.get("error_class").is_none());
}
