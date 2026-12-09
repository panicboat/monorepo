use chrono::{DateTime, Duration, Utc};
use domain::footprints::policies::unread;

fn at(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .with_timezone(&Utc)
}

#[test]
fn unread_is_strictly_after_the_last_read() {
    let last_read = at("2026-12-01T10:00:00.123456Z");
    let tick = Duration::microseconds(1);

    assert!(unread::is_unread(last_read, None));
    assert!(!unread::is_unread(last_read, Some(last_read)));
    assert!(unread::is_unread(last_read + tick, Some(last_read)));
    assert!(!unread::is_unread(last_read - tick, Some(last_read)));
}
