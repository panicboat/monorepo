use chrono::{DateTime, SecondsFormat, Utc};

pub fn iso8601_seconds(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_created_at_like_ruby() {
        let at = DateTime::parse_from_rfc3339("2026-11-28T01:02:03.456Z")
            .unwrap()
            .with_timezone(&Utc);

        assert_eq!(iso8601_seconds(at), "2026-11-28T01:02:03+00:00");
    }
}
