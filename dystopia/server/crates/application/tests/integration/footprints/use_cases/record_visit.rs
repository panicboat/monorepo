use std::sync::atomic::Ordering;

use application::footprints::use_cases::RecordVisitError;
use chrono::Duration;

use crate::footprints::support::{
    Breaker, Fixture, SIBLING, UNKNOWN, VIEWER, VISITOR, now, profile,
};

#[tokio::test]
async fn record_visit_inserts_a_row_with_a_visit_count_of_1_on_the_first_visit() {
    let fx = Fixture::populated();

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    let visit = fx
        .footprints
        .stored_visit(profile(VISITOR), profile(VIEWER))
        .unwrap();
    assert_eq!(visit.visit_count, 1);
    assert_eq!(visit.last_visited_at, now());
    assert_eq!(fx.footprints.stored_visit_count(), 1);
}

#[tokio::test]
async fn record_visit_keeps_a_single_row_and_counts_a_revisit_with_the_time_of_the_revisit() {
    let fx = Fixture::populated();
    let revisit_at = now() + Duration::minutes(1);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();
    fx.record_visit_at(revisit_at)
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    let visit = fx
        .footprints
        .stored_visit(profile(VISITOR), profile(VIEWER))
        .unwrap();
    assert_eq!(fx.footprints.stored_visit_count(), 1);
    assert_eq!(visit.visit_count, 2);
    assert_eq!(visit.last_visited_at, revisit_at);
}

#[tokio::test]
async fn record_visit_records_a_visit_between_profiles_of_the_same_account() {
    let fx = Fixture::populated();

    fx.record_visit()
        .call(profile(VIEWER), SIBLING)
        .await
        .unwrap();

    assert!(
        fx.footprints
            .stored_visit(profile(VIEWER), profile(SIBLING))
            .is_some()
    );
}

#[tokio::test]
async fn record_visit_ignores_a_visit_to_oneself() {
    let fx = Fixture::populated();

    fx.record_visit()
        .call(profile(VISITOR), VISITOR)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_ignores_a_visit_when_the_visitor_blocks_the_visited() {
    let fx = Fixture::populated();
    fx.block(VISITOR, VIEWER);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_ignores_a_visit_when_the_visited_blocks_the_visitor() {
    let fx = Fixture::populated();
    fx.block(VIEWER, VISITOR);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_ignores_a_visitor_who_turned_recording_off() {
    let fx = Fixture::populated();
    fx.stop_recording_visits(VISITOR);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_does_not_depend_on_the_preference_of_the_visited() {
    let fx = Fixture::populated();
    fx.stop_recording_visits(VIEWER);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 1);
}

#[tokio::test]
async fn record_visit_ignores_a_visited_profile_that_is_not_visible() {
    let fx = Fixture::populated();
    fx.hide_profile(VIEWER);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_ignores_an_unknown_visited_profile() {
    let fx = Fixture::populated();
    let record_visit = fx.record_visit();

    for visited in [
        "",
        "not-a-profile-id",
        "0190a0000000700080000000000000ff",
        UNKNOWN,
    ] {
        record_visit
            .call(profile(VISITOR), visited)
            .await
            .unwrap_or_else(|error| panic!("{visited:?}: {error}"));
    }

    assert_eq!(fx.footprints.stored_visit_count(), 0);
}

#[tokio::test]
async fn record_visit_looks_nothing_up_for_a_visit_to_oneself() {
    let fx = Fixture::populated();
    fx.blocks.erroring.store(true, Ordering::SeqCst);
    fx.preferences.erroring.store(true, Ordering::SeqCst);
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    fx.footprints.erroring.store(true, Ordering::SeqCst);

    fx.record_visit()
        .call(profile(VISITOR), VISITOR)
        .await
        .unwrap();
}

#[tokio::test]
async fn record_visit_reads_neither_the_preference_nor_the_visited_profile_for_a_blocked_visit() {
    let fx = Fixture::populated();
    fx.block(VIEWER, VISITOR);
    fx.preferences.erroring.store(true, Ordering::SeqCst);
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    fx.footprints.erroring.store(true, Ordering::SeqCst);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();
}

#[tokio::test]
async fn record_visit_does_not_read_the_visited_profile_when_the_visitor_turned_recording_off() {
    let fx = Fixture::populated();
    fx.stop_recording_visits(VISITOR);
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    fx.footprints.erroring.store(true, Ordering::SeqCst);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();
}

#[tokio::test]
async fn record_visit_does_not_write_for_a_visited_profile_that_is_not_visible() {
    let fx = Fixture::populated();
    fx.hide_profile(VIEWER);
    fx.footprints.erroring.store(true, Ordering::SeqCst);

    fx.record_visit()
        .call(profile(VISITOR), VIEWER)
        .await
        .unwrap();
}

#[tokio::test]
async fn record_visit_fails_with_port_when_a_lookup_or_the_write_fails() {
    let breakers: [Breaker; 4] = [
        ("blocks", |fx| {
            fx.blocks.erroring.store(true, Ordering::SeqCst)
        }),
        ("preferences", |fx| {
            fx.preferences.erroring.store(true, Ordering::SeqCst)
        }),
        ("profiles", |fx| {
            fx.profile.profiles.erroring.store(true, Ordering::SeqCst)
        }),
        ("footprints", |fx| {
            fx.footprints.erroring.store(true, Ordering::SeqCst)
        }),
    ];

    for (name, break_it) in breakers {
        let fx = Fixture::populated();
        break_it(&fx);

        let error = fx
            .record_visit()
            .call(profile(VISITOR), VIEWER)
            .await
            .unwrap_err();

        assert!(matches!(error, RecordVisitError::Port(_)), "{name}");
        assert_eq!(error.to_string(), "the connection closed", "{name}");
    }
}
