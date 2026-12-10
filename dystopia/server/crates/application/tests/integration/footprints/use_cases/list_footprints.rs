use std::sync::atomic::Ordering;

use application::footprints::use_cases::{FootprintPage, ListFootprintsError};
use domain::profile::values::ProfileId;

use crate::footprints::support::{
    Breaker, FIFTH_VISITOR, FOURTH_VISITOR, Fixture, SECOND_VISITOR, THIRD_VISITOR, VIEWER,
    VISITOR, now, profile,
};

fn visitors_of(page: &FootprintPage) -> Vec<ProfileId> {
    page.footprints
        .iter()
        .map(|footprint| footprint.visitor.profile_id)
        .collect()
}

#[tokio::test]
async fn list_footprints_returns_the_visits_to_the_viewer_with_the_newest_first() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 2);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 1);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert_eq!(
        visitors_of(&page),
        vec![profile(SECOND_VISITOR), profile(VISITOR)]
    );
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn list_footprints_returns_the_visitor_summary_and_the_visit_of_each_row() {
    let fx = Fixture::populated();
    let visit = fx.seed_revisited(VISITOR, VIEWER, 3, 4);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert_eq!(page.footprints.len(), 1);
    let footprint = &page.footprints[0];
    assert_eq!(footprint.visitor.profile_id, profile(VISITOR));
    assert_eq!(footprint.visitor.username, "mika");
    assert_eq!(footprint.visitor.display_name, "みか");
    assert_eq!(footprint.last_visited_at, visit.last_visited_at);
    assert_eq!(footprint.visit_count, 4);
}

#[tokio::test]
async fn list_footprints_returns_only_the_visits_to_the_viewer() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, SECOND_VISITOR, 1);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 2);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert_eq!(visitors_of(&page), vec![profile(THIRD_VISITOR)]);
}

#[tokio::test]
async fn list_footprints_excludes_visitors_blocked_in_either_direction() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 1);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 2);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 3);
    fx.block(VIEWER, VISITOR);
    fx.block(SECOND_VISITOR, VIEWER);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert_eq!(visitors_of(&page), vec![profile(THIRD_VISITOR)]);
}

#[tokio::test]
async fn list_footprints_tags_the_rows_visited_after_the_last_read_as_unread() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 10);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 5);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 1);
    fx.seed_read_at(VIEWER, 5);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    let unread: Vec<(ProfileId, bool)> = page
        .footprints
        .iter()
        .map(|footprint| (footprint.visitor.profile_id, footprint.is_unread))
        .collect();
    assert_eq!(
        unread,
        vec![
            (profile(THIRD_VISITOR), true),
            (profile(SECOND_VISITOR), false),
            (profile(VISITOR), false),
        ]
    );
}

#[tokio::test]
async fn list_footprints_tags_every_row_as_unread_when_the_viewer_never_read() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 10);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 5);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert!(page.footprints.iter().all(|footprint| footprint.is_unread));
    assert_eq!(page.footprints.len(), 2);
}

#[tokio::test]
async fn list_footprints_fills_a_page_past_hidden_visitors() {
    let fx = Fixture::populated();
    fx.seed_visit(FOURTH_VISITOR, VIEWER, 1);
    fx.seed_visit(VISITOR, VIEWER, 2);
    fx.seed_visit(FIFTH_VISITOR, VIEWER, 3);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 4);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 5);
    fx.hide_profile(FOURTH_VISITOR);
    fx.hide_profile(FIFTH_VISITOR);
    let list_footprints = fx.list_footprints();

    let first = list_footprints
        .call(profile(VIEWER), 2, None)
        .await
        .unwrap();
    let second = list_footprints
        .call(profile(VIEWER), 2, first.next_cursor.clone())
        .await
        .unwrap();

    assert_eq!(
        visitors_of(&first),
        vec![profile(VISITOR), profile(SECOND_VISITOR)]
    );
    assert!(first.has_more);
    assert!(first.next_cursor.is_some());
    assert_eq!(visitors_of(&second), vec![profile(THIRD_VISITOR)]);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, None);
}

#[tokio::test]
async fn list_footprints_reports_no_more_when_only_hidden_visitors_remain() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 1);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 60);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 120);
    fx.hide_profile(SECOND_VISITOR);
    fx.hide_profile(THIRD_VISITOR);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 1, None)
        .await
        .unwrap();

    assert_eq!(visitors_of(&page), vec![profile(VISITOR)]);
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn list_footprints_does_not_show_a_blocked_visitor_in_a_filled_page() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 1);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 2);
    fx.seed_visit(THIRD_VISITOR, VIEWER, 3);
    fx.block(VIEWER, SECOND_VISITOR);

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 2, None)
        .await
        .unwrap();

    assert_eq!(
        visitors_of(&page),
        vec![profile(VISITOR), profile(THIRD_VISITOR)]
    );
    assert!(!page.has_more);
}

#[tokio::test]
async fn list_footprints_reads_unread_before_mark_read() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 1);
    let list_footprints = fx.list_footprints();

    let before = list_footprints
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();
    let read_state_after_listing = fx.footprints.stored_read_state(profile(VIEWER));
    fx.mark_read_at(now()).call(profile(VIEWER)).await.unwrap();
    let after = list_footprints
        .call(profile(VIEWER), 20, None)
        .await
        .unwrap();

    assert!(before.footprints[0].is_unread);
    assert_eq!(read_state_after_listing, None);
    assert!(!after.footprints[0].is_unread);
}

#[tokio::test]
async fn list_footprints_uses_20_for_no_limit_and_caps_the_limit_at_50() {
    let fx = Fixture::populated();
    fx.seed_visitors(51);
    let list_footprints = fx.list_footprints();

    let by_default = list_footprints
        .call(profile(VIEWER), 0, None)
        .await
        .unwrap();
    let capped = list_footprints
        .call(profile(VIEWER), 1000, None)
        .await
        .unwrap();
    let requested = list_footprints
        .call(profile(VIEWER), 7, None)
        .await
        .unwrap();

    assert_eq!(by_default.footprints.len(), 20);
    assert!(by_default.has_more);
    assert_eq!(capped.footprints.len(), 50);
    assert!(capped.has_more);
    assert_eq!(requested.footprints.len(), 7);
}

#[tokio::test]
async fn list_footprints_continues_after_the_cursor_without_repeating_a_visitor() {
    let fx = Fixture::populated();
    let visitors = fx.seed_visitors(5);
    let list_footprints = fx.list_footprints();

    let first = list_footprints
        .call(profile(VIEWER), 3, None)
        .await
        .unwrap();
    let second = list_footprints
        .call(profile(VIEWER), 3, first.next_cursor.clone())
        .await
        .unwrap();

    let walked: Vec<ProfileId> = visitors_of(&first)
        .into_iter()
        .chain(visitors_of(&second))
        .collect();
    let expected: Vec<ProfileId> = visitors.iter().map(|visitor| profile(visitor)).collect();
    assert_eq!(walked, expected);
    assert!(first.has_more);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, None);
}

#[tokio::test]
async fn list_footprints_returns_an_empty_page_without_a_visit() {
    let fx = Fixture::populated();

    let page = fx
        .list_footprints()
        .call(profile(VIEWER), 0, None)
        .await
        .unwrap();

    assert!(page.footprints.is_empty());
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn list_footprints_fails_with_port_when_a_lookup_fails() {
    let breakers: [Breaker; 3] = [
        ("footprints", |fx| {
            fx.footprints.erroring.store(true, Ordering::SeqCst)
        }),
        ("profiles", |fx| {
            fx.profile.profiles.erroring.store(true, Ordering::SeqCst)
        }),
        ("blocks", |fx| {
            fx.blocks.erroring.store(true, Ordering::SeqCst)
        }),
    ];

    for (name, break_it) in breakers {
        let fx = Fixture::populated();
        fx.seed_visit(VISITOR, VIEWER, 1);
        break_it(&fx);

        let error = fx
            .list_footprints()
            .call(profile(VIEWER), 0, None)
            .await
            .unwrap_err();

        assert!(matches!(error, ListFootprintsError::Port(_)), "{name}");
        assert_eq!(error.to_string(), "the connection closed", "{name}");
    }
}
