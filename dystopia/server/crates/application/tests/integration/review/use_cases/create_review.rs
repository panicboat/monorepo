use std::sync::atomic::Ordering;

use application::profile::ports::ProfileRecord;
use application::review::ports::{ReviewRepository, ReviewScope};
use application::review::use_cases::{CreateReviewError, ReviewView};
use chrono::{NaiveDate, TimeZone, Utc};
use domain::review::values::{RawEventInput, Stage};

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, attached, attaching,
    clock_time, media_id, record, reservation_event, service_event,
};

const OWN_CAST_PROFILE: &str = "0190a000-0000-7000-8000-000000000031";

async fn create(
    fx: &Fixture,
    author: Actor,
    target: &str,
    rating: Option<i32>,
    event: RawEventInput,
) -> Result<ReviewView, CreateReviewError> {
    fx.create_review()
        .call(author.acting(), target, rating, event)
        .await
}

async fn review_count(fx: &Fixture) -> usize {
    fx.reviews
        .list(ReviewScope::Recent, None, 100)
        .await
        .unwrap()
        .len()
}

fn assert_invalid(result: Result<impl std::fmt::Debug, CreateReviewError>, message: &str) {
    match result {
        Err(CreateReviewError::Invalid(actual)) => assert_eq!(actual, message),
        other => panic!("expected Invalid({message}), got {other:?}"),
    }
}

#[tokio::test]
async fn create_stores_the_review_with_its_first_event_and_presents_the_profiles() {
    let fx = Fixture::new();

    let view = create(&fx, GUEST, OPEN_CAST.profile, None, reservation_event())
        .await
        .unwrap();

    assert_eq!(view.review.rating, None);
    assert!(view.is_mine);
    assert_eq!(
        view.author.as_ref().map(|author| author.profile_id),
        Some(GUEST.profile_id())
    );
    assert_eq!(
        view.target.as_ref().map(|target| target.profile_id),
        Some(OPEN_CAST.profile_id())
    );
    assert_eq!(view.review.author_account, GUEST.account_id());
    let events: Vec<(Stage, &str, Vec<String>)> = view
        .review
        .events
        .iter()
        .map(|event| (event.stage, event.outcome.as_str(), event.tags.clone()))
        .collect();
    assert_eq!(
        events,
        vec![(
            Stage::Reservation,
            "booked",
            vec!["quick_reply".to_string()]
        )]
    );
    assert_eq!(view.review.id.as_uuid().get_version_num(), 7);
    assert_eq!(view.review.events[0].id.as_uuid().get_version_num(), 7);
    assert_eq!(
        view.review.last_occurred_on,
        NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()
    );
    assert_eq!(view.review.created_at, clock_time());
    assert_eq!(fx.reviews.stored(view.review.id), Some(view.review));
}

#[tokio::test]
async fn create_stores_the_rating() {
    let fx = Fixture::new();

    let view = create(&fx, GUEST, OPEN_CAST.profile, Some(4), reservation_event())
        .await
        .unwrap();

    assert_eq!(view.review.rating.map(|rating| rating.value()), Some(4));
}

#[tokio::test]
async fn create_rejects_non_guest_before_validating() {
    let fx = Fixture::new();
    let invalid_event = RawEventInput {
        outcome: "satisfied".to_string(),
        ..reservation_event()
    };

    let result = create(&fx, OPEN_CAST, "not-a-uuid", Some(9), invalid_event).await;

    assert!(matches!(
        result,
        Err(CreateReviewError::Forbidden("Guest only"))
    ));
}

#[tokio::test]
async fn create_rejects_the_rating_before_the_target() {
    let fx = Fixture::new();

    let result = create(&fx, GUEST, VIEWER.profile, Some(6), reservation_event()).await;

    assert_invalid(result, "Rating must be 1..5");
}

#[tokio::test]
async fn create_rejects_a_guest_target_and_an_unreadable_id() {
    let fx = Fixture::new();

    for target in [VIEWER.profile, "not-a-uuid"] {
        let result = create(&fx, GUEST, target, None, reservation_event()).await;

        assert_invalid(result, "Target must be a cast");
    }
}

#[tokio::test]
async fn create_rejects_invisible_cast() {
    let fx = Fixture::new();
    fx.disable(OPEN_CAST);

    let result = create(&fx, GUEST, OPEN_CAST.profile, None, reservation_event()).await;

    assert_invalid(result, "Target must be a cast");
}

#[tokio::test]
async fn create_rejects_own_account_target() {
    let fx = Fixture::new();
    fx.profiles.add(
        GUEST.account_id(),
        ProfileRecord {
            role_code: 2,
            ..record(OWN_CAST_PROFILE)
        },
    );

    let result = create(&fx, GUEST, OWN_CAST_PROFILE, None, reservation_event()).await;

    assert_invalid(result, "Cannot review a profile of your own account");
    assert_eq!(review_count(&fx).await, 0);
}

#[tokio::test]
async fn create_checks_the_target_before_the_event() {
    let fx = Fixture::new();
    let invalid_event = RawEventInput {
        stage: None,
        ..reservation_event()
    };

    let result = create(&fx, GUEST, VIEWER.profile, None, invalid_event).await;

    assert_invalid(result, "Target must be a cast");
}

#[tokio::test]
async fn create_keeps_nothing_when_the_first_event_is_invalid() {
    let fx = Fixture::new();
    let invalid_event = RawEventInput {
        outcome: "satisfied".to_string(),
        ..reservation_event()
    };

    let result = create(&fx, GUEST, OPEN_CAST.profile, None, invalid_event).await;

    assert_invalid(result, "Unknown outcome for the stage");
    assert_eq!(review_count(&fx).await, 0);
}

#[tokio::test]
async fn create_accepts_today_in_japan_before_utc_midnight() {
    let mut fx = Fixture::new();
    fx.now = Utc.with_ymd_and_hms(2026, 11, 30, 15, 30, 0).unwrap();
    let today = RawEventInput {
        occurred_on: "2026-12-01".to_string(),
        ..reservation_event()
    };
    let tomorrow = RawEventInput {
        occurred_on: "2026-12-02".to_string(),
        ..reservation_event()
    };

    let view = create(&fx, GUEST, OPEN_CAST.profile, None, today)
        .await
        .unwrap();
    let result = create(&fx, GUEST, OPEN_CAST.profile, None, tomorrow).await;

    assert_eq!(
        view.review.last_occurred_on,
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    );
    assert_invalid(result, "Occurred date is in the future");
}

#[tokio::test]
async fn create_saves_the_attachments_of_the_first_event() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    let event = attaching(service_event(), &[(media_id(1), "image")]);

    let view = create(&fx, LOCKED_GUEST, OPEN_CAST.profile, None, event)
        .await
        .unwrap();

    let stored = fx.reviews.stored(view.review.id).unwrap();
    assert_eq!(stored.media_ids(), vec![media_id(1)]);
    assert_eq!(attached(&view, view.review.events[0].id), vec![media_id(1)]);
}

#[tokio::test]
async fn create_refuses_media_another_profile_uploaded_and_keeps_no_review() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST_ALT, media_id(1));
    let event = attaching(service_event(), &[(media_id(1), "image")]);

    let result = create(&fx, LOCKED_GUEST, OPEN_CAST.profile, None, event).await;

    assert_invalid(
        result,
        "Only media the acting profile uploaded can be attached",
    );
    assert_eq!(review_count(&fx).await, 0);
}

#[tokio::test]
async fn create_reports_a_failed_write_as_port() {
    let fx = Fixture::new();
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = create(&fx, GUEST, OPEN_CAST.profile, None, reservation_event()).await;

    assert!(matches!(result, Err(CreateReviewError::Port(_))));
}
