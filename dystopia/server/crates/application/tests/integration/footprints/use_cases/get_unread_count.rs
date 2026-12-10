use std::sync::atomic::Ordering;

use application::footprints::use_cases::{FootprintPage, GetUnreadCountError};

use crate::footprints::support::{
    Breaker, FIFTH_VISITOR, FOURTH_VISITOR, Fixture, SECOND_VISITOR, THIRD_VISITOR, VIEWER,
    VISITOR, profile,
};

#[tokio::test]
async fn get_unread_count_is_0_when_there_is_no_visit() {
    let fx = Fixture::populated();

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 0);
}

#[tokio::test]
async fn get_unread_count_counts_every_visit_when_the_viewer_never_read() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 2);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 1);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 2);
}

#[tokio::test]
async fn get_unread_count_treats_a_visit_at_the_exact_read_time_as_read() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 5);
    fx.seed_read_at(VIEWER, 5);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 0);
}

#[tokio::test]
async fn get_unread_count_counts_only_the_visits_after_the_read_time() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, VIEWER, 10);
    fx.seed_read_at(VIEWER, 5);
    fx.seed_visit(SECOND_VISITOR, VIEWER, 1);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 1);
}

#[tokio::test]
async fn get_unread_count_counts_a_visitor_once_however_often_they_came() {
    let fx = Fixture::populated();
    fx.seed_revisited(VISITOR, VIEWER, 1, 7);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 1);
}

#[tokio::test]
async fn get_unread_count_ignores_the_visits_to_other_profiles() {
    let fx = Fixture::populated();
    fx.seed_visit(VISITOR, SECOND_VISITOR, 1);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 0);
}

#[tokio::test]
async fn get_unread_count_does_not_count_visitors_blocked_by_the_viewer_or_blocking_the_viewer() {
    let fx = Fixture::populated();
    for visitor in [VISITOR, SECOND_VISITOR, THIRD_VISITOR] {
        fx.seed_visit(visitor, VIEWER, 1);
    }
    fx.block(VIEWER, SECOND_VISITOR);
    fx.block(THIRD_VISITOR, VIEWER);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 1);
}

#[tokio::test]
async fn get_unread_count_does_not_count_visitors_who_are_not_visible() {
    let fx = Fixture::populated();
    for visitor in [VISITOR, SECOND_VISITOR] {
        fx.seed_visit(visitor, VIEWER, 1);
    }
    fx.hide_profile(SECOND_VISITOR);

    let count = fx.get_unread_count().call(profile(VIEWER)).await.unwrap();

    assert_eq!(count, 1);
}

#[tokio::test]
async fn unread_count_matches_the_listed_visitors() {
    let fx = Fixture::populated();
    let visitors = [
        VISITOR,
        SECOND_VISITOR,
        THIRD_VISITOR,
        FOURTH_VISITOR,
        FIFTH_VISITOR,
    ];
    for (minutes_ago, visitor) in (1..).zip(visitors) {
        fx.seed_visit(visitor, VIEWER, minutes_ago);
    }
    fx.block(VIEWER, THIRD_VISITOR);
    fx.block(FOURTH_VISITOR, VIEWER);
    fx.hide_profile(FIFTH_VISITOR);
    let list_footprints = fx.list_footprints();
    let get_unread_count = fx.get_unread_count();

    let listed_before_read = list_footprints
        .call(profile(VIEWER), 0, None)
        .await
        .unwrap();
    let count_before_read = get_unread_count.call(profile(VIEWER)).await.unwrap();
    fx.seed_read_at(VIEWER, 2);
    let listed_after_read = list_footprints
        .call(profile(VIEWER), 0, None)
        .await
        .unwrap();
    let count_after_read = get_unread_count.call(profile(VIEWER)).await.unwrap();

    let unread_of = |page: &FootprintPage| {
        page.footprints
            .iter()
            .filter(|footprint| footprint.is_unread)
            .count()
    };
    assert_eq!(listed_before_read.footprints.len(), 2);
    assert_eq!(count_before_read, 2);
    assert_eq!(
        usize::try_from(count_before_read).unwrap(),
        unread_of(&listed_before_read)
    );
    assert_eq!(listed_after_read.footprints.len(), 2);
    assert_eq!(count_after_read, 1);
    assert_eq!(
        usize::try_from(count_after_read).unwrap(),
        unread_of(&listed_after_read)
    );
}

#[tokio::test]
async fn get_unread_count_fails_with_port_when_a_lookup_fails() {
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
            .get_unread_count()
            .call(profile(VIEWER))
            .await
            .unwrap_err();

        assert!(matches!(error, GetUnreadCountError::Port(_)), "{name}");
        assert_eq!(error.to_string(), "the connection closed", "{name}");
    }
}
