use application::footprints::ports::Visit;
use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use domain::footprints::values::VisitId;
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
    cleanup.track_footprints_profile(id);
    ProfileId::new(id)
}

pub fn visit(
    visitor: ProfileId,
    visited: ProfileId,
    last_visited_at: DateTime<Utc>,
    visit_count: i32,
) -> Visit {
    Visit {
        id: VisitId::generate(),
        visitor,
        visited,
        last_visited_at,
        visit_count,
    }
}

pub fn encode(json: &str) -> Cursor {
    Cursor::new(URL_SAFE_NO_PAD.encode(json))
}

pub fn decode(cursor: &Cursor) -> String {
    String::from_utf8(URL_SAFE_NO_PAD.decode(cursor.as_str()).unwrap()).unwrap()
}
