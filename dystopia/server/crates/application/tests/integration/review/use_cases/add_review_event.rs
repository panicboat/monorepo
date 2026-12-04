use std::sync::atomic::Ordering;

use application::review::use_cases::{AddReviewEventError, ReviewView};
use chrono::{Duration, NaiveDate};
use domain::review::values::RawEventInput;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, attached, attaching,
    create_by, media_id, reservation_event, service_event,
};

async fn add(
    fx: &Fixture,
    actor: Actor,
    review_id: &str,
    event: RawEventInput,
) -> Result<ReviewView, AddReviewEventError> {
    fx.add_review_event()
        .call(actor.acting(), review_id, event)
        .await
}

fn assert_invalid(result: Result<ReviewView, AddReviewEventError>, message: &str) {
    match result {
        Err(AddReviewEventError::Invalid(actual)) => assert_eq!(actual, message),
        other => panic!("expected Invalid({message}), got {other:?}"),
    }
}

fn unknown_outcome() -> RawEventInput {
    RawEventInput {
        outcome: "satisfied".to_string(),
        ..reservation_event()
    }
}

#[tokio::test]
async fn add_appends_the_event_and_records_activity() {
    let mut fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.now += Duration::minutes(5);
    let later = RawEventInput {
        occurred_on: "2026-10-02".to_string(),
        ..service_event()
    };

    let view = add(&fx, GUEST, &created.review.id.to_string(), later)
        .await
        .unwrap();

    assert_eq!(view.review.events.len(), 2);
    let added = &view.review.events[1];
    assert_eq!(added.outcome, "satisfied");
    assert_eq!(added.created_at, fx.now);
    assert_eq!(added.id.as_uuid().get_version_num(), 7);
    assert_eq!(view.review.last_activity_at, fx.now);
    assert_eq!(view.review.updated_at, fx.now);
    assert_eq!(
        view.review.last_occurred_on,
        NaiveDate::from_ymd_opt(2026, 10, 2).unwrap()
    );
    assert!(view.is_mine);
    assert_eq!(fx.reviews.stored(created.review.id), Some(view.review));
}

#[tokio::test]
async fn add_event_validates_before_checking_author() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    let id = created.review.id.to_string();

    assert_invalid(
        add(&fx, VIEWER, &id, unknown_outcome()).await,
        "Unknown outcome for the stage",
    );
    assert_invalid(
        add(&fx, OPEN_CAST, &id, unknown_outcome()).await,
        "Unknown outcome for the stage",
    );
    assert_invalid(
        add(&fx, GUEST, "abc", unknown_outcome()).await,
        "Unknown outcome for the stage",
    );
}

#[tokio::test]
async fn add_checks_guest_then_review_then_author() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    let id = created.review.id.to_string();

    assert!(matches!(
        add(&fx, OPEN_CAST, "abc", service_event()).await,
        Err(AddReviewEventError::Forbidden("Guest only"))
    ));
    assert_invalid(
        add(&fx, GUEST, "abc", service_event()).await,
        "Review not found",
    );
    assert_invalid(
        add(
            &fx,
            GUEST,
            "0190a000-0000-7000-8000-000000009999",
            service_event(),
        )
        .await,
        "Review not found",
    );
    assert!(matches!(
        add(&fx, VIEWER, &id, service_event()).await,
        Err(AddReviewEventError::Forbidden("Not the author"))
    ));
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().events.len(),
        1
    );
}

#[tokio::test]
async fn add_checks_the_author_before_media_ownership() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.upload_media(LOCKED_GUEST, media_id(1));

    let result = add(
        &fx,
        VIEWER,
        &created.review.id.to_string(),
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;

    assert!(matches!(
        result,
        Err(AddReviewEventError::Forbidden("Not the author"))
    ));
}

#[tokio::test]
async fn add_saves_the_attachments_of_the_added_event() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = create_by(&fx, GUEST, reservation_event()).await;

    let later = RawEventInput {
        occurred_on: "2026-10-02".to_string(),
        ..service_event()
    };

    let view = add(
        &fx,
        GUEST,
        &created.review.id.to_string(),
        attaching(later, &[(media_id(1), "image")]),
    )
    .await
    .unwrap();

    let added = view.review.events[1].id;
    assert_eq!(attached(&view, added), vec![media_id(1)]);
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().media_ids(),
        vec![media_id(1)]
    );
    assert_eq!(view.media.get(&added).map(Vec::len), Some(1));
}

#[tokio::test]
async fn add_refuses_media_another_profile_uploaded_even_of_the_same_account() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;

    let result = add(
        &fx,
        LOCKED_GUEST_ALT,
        &created.review.id.to_string(),
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;

    assert_invalid(
        result,
        "Only media the acting profile uploaded can be attached",
    );
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().events.len(),
        1
    );
}

#[tokio::test]
async fn add_refuses_a_sibling_attaching_its_own_media_to_another_personas_review() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST_ALT, media_id(1));
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;

    let result = add(
        &fx,
        LOCKED_GUEST_ALT,
        &created.review.id.to_string(),
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;

    assert_invalid(result, "Only the writing profile can attach new media");
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().events.len(),
        1
    );
}

#[tokio::test]
async fn add_lets_a_sibling_add_an_event_without_media() {
    let fx = Fixture::new();
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;

    let view = add(
        &fx,
        LOCKED_GUEST_ALT,
        &created.review.id.to_string(),
        service_event(),
    )
    .await
    .unwrap();

    assert_eq!(view.review.events.len(), 2);
    assert_eq!(view.review.author_profile, LOCKED_GUEST.profile_id());
}

#[tokio::test]
async fn add_reports_a_failed_write_as_port() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = add(&fx, GUEST, &created.review.id.to_string(), service_event()).await;

    assert!(matches!(result, Err(AddReviewEventError::Port(_))));
}

#[tokio::test]
async fn add_accepts_an_event_after_the_cast_is_disabled() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.disable(OPEN_CAST);

    let view = add(&fx, GUEST, &created.review.id.to_string(), service_event())
        .await
        .unwrap();

    assert_eq!(view.review.events.len(), 2);
    assert_eq!(view.review.target_profile, OPEN_CAST.profile_id());
}
