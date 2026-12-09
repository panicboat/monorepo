use application::footprints::use_cases::{FootprintPage, FootprintView};
use application::profile::use_cases::ProfileSummary;
use application::shared::Cursor;
use chrono::{TimeZone, Utc};
use domain::profile::values::ProfileId;
use presentation::grpc::footprints::presenters::FootprintPresenter;
use presentation::grpc::stub::footprints::v1 as pb;
use presentation::grpc::stub::profile::v1 as profile_pb;

const VISITOR: &str = "0190a000-0000-7000-8000-000000000095";

fn visitor() -> ProfileSummary {
    ProfileSummary {
        profile_id: ProfileId::parse(VISITOR).unwrap(),
        username: "visitor".to_string(),
        display_name: "Visitor".to_string(),
        avatar_url: "https://cdn.test/v.jpg".to_string(),
        is_private: true,
        role: 1,
        industry: "".to_string(),
    }
}

fn view(is_unread: bool) -> FootprintView {
    FootprintView {
        visitor: visitor(),
        last_visited_at: Utc.timestamp_opt(1_764_925_200, 123_456_000).unwrap(),
        visit_count: 4,
        is_unread,
    }
}

#[test]
fn presents_a_footprint_with_its_visitor_time_count_and_unread_flag() {
    let presented = FootprintPresenter::footprint(&view(true));

    assert_eq!(
        presented,
        pb::Footprint {
            visitor: Some(profile_pb::ProfileSummary {
                profile_id: VISITOR.to_string(),
                username: "visitor".to_string(),
                display_name: "Visitor".to_string(),
                avatar_url: "https://cdn.test/v.jpg".to_string(),
                is_private: true,
                role: 1,
                industry: "".to_string(),
            }),
            last_visited_at: Some(prost_types::Timestamp {
                seconds: 1_764_925_200,
                nanos: 123_456_000,
            }),
            is_unread: true,
            visit_count: 4,
        }
    );
}

#[test]
fn presents_a_page_with_or_without_a_next_cursor() {
    let page = |next_cursor: Option<Cursor>| FootprintPage {
        footprints: vec![view(false)],
        next_cursor,
        has_more: true,
    };

    let last = FootprintPresenter::page(&page(None));
    let more = FootprintPresenter::page(&page(Some(Cursor::new("next".to_string()))));

    assert_eq!(last.footprints.len(), 1);
    assert!(!last.footprints[0].is_unread);
    assert_eq!(last.next_cursor, "");
    assert!(last.has_more);
    assert_eq!(more.next_cursor, "next");
}
