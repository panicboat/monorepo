use std::sync::atomic::Ordering;

use application::review::use_cases::{DeleteReviewEventError, ReviewView};
use chrono::{Duration, NaiveDate};
use domain::review::values::RawEventInput;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, attaching, create_by,
    media_id, reservation_event, service_event,
};

async fn remove(
    fx: &Fixture,
    actor: Actor,
    event_id: &str,
) -> Result<Option<ReviewView>, DeleteReviewEventError> {
    fx.delete_review_event()
        .call(actor.acting(), event_id)
        .await
}

async fn add(fx: &Fixture, actor: Actor, review: &ReviewView, event: RawEventInput) -> ReviewView {
    fx.add_review_event()
        .call(actor.acting(), &review.review.id.to_string(), event)
        .await
        .unwrap()
}

fn later_service_event() -> RawEventInput {
    RawEventInput {
        occurred_on: "2026-10-05".to_string(),
        ..service_event()
    }
}

#[tokio::test]
async fn delete_event_removes_the_event_and_keeps_the_rated_review() {
    let mut fx = Fixture::new();
    let created = fx
        .create_review()
        .call(
            GUEST.acting(),
            OPEN_CAST.profile,
            Some(4),
            reservation_event(),
        )
        .await
        .unwrap();
    let added = add(&fx, GUEST, &created, later_service_event()).await;
    fx.now += Duration::minutes(5);

    let remaining = remove(&fx, GUEST, &added.review.events[1].id.to_string())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        remaining.review.rating.map(|rating| rating.value()),
        Some(4)
    );
    assert_eq!(
        remaining
            .review
            .events
            .iter()
            .map(|event| event.id)
            .collect::<Vec<_>>(),
        vec![created.review.events[0].id]
    );
    assert_eq!(
        remaining.review.last_occurred_on,
        NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()
    );
    assert_eq!(remaining.review.updated_at, fx.now);
    assert_eq!(
        remaining.review.last_activity_at,
        added.review.last_activity_at
    );
    assert!(remaining.is_mine);
    assert_eq!(fx.reviews.stored(created.review.id), Some(remaining.review));
}

#[tokio::test]
async fn delete_last_event_deletes_review_and_discards_all_media() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = create_by(
        &fx,
        GUEST,
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;

    let remaining = remove(&fx, GUEST, &created.review.events[0].id.to_string())
        .await
        .unwrap();

    assert_eq!(remaining, None);
    assert_eq!(fx.reviews.stored(created.review.id), None);
    assert!(!fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn delete_event_discards_its_media_while_the_review_stays() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    fx.upload_media(GUEST, media_id(2));
    let created = create_by(
        &fx,
        GUEST,
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;
    let added = add(
        &fx,
        GUEST,
        &created,
        attaching(later_service_event(), &[(media_id(2), "video")]),
    )
    .await;

    let remaining = remove(&fx, GUEST, &added.review.events[1].id.to_string())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(remaining.review.events.len(), 1);
    assert!(fx.media_exists(media_id(1)));
    assert!(!fx.media_exists(media_id(2)));
}

#[tokio::test]
async fn author_deletes_an_event_from_other_profile_of_same_account() {
    let fx = Fixture::new();
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;
    let added = add(&fx, LOCKED_GUEST, &created, later_service_event()).await;

    let remaining = remove(
        &fx,
        LOCKED_GUEST_ALT,
        &added.review.events[1].id.to_string(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(remaining.review.events.len(), 1);
}

#[tokio::test]
async fn delete_event_checks_guest_then_event_then_author() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = create_by(
        &fx,
        GUEST,
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;
    let event = created.review.events[0].id.to_string();

    assert!(matches!(
        remove(&fx, OPEN_CAST, "abc").await,
        Err(DeleteReviewEventError::Forbidden("Guest only"))
    ));
    for id in ["abc", "0190a000-0000-7000-8000-000000009999"] {
        match remove(&fx, GUEST, id).await {
            Err(DeleteReviewEventError::Invalid(message)) => {
                assert_eq!(message, "Event not found")
            }
            other => panic!("expected Event not found, got {other:?}"),
        }
    }
    assert!(matches!(
        remove(&fx, VIEWER, &event).await,
        Err(DeleteReviewEventError::Forbidden("Not the author"))
    ));
    assert_eq!(fx.reviews.stored(created.review.id), Some(created.review));
    assert!(fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn delete_event_reports_a_failed_write_as_port() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = remove(&fx, GUEST, &created.review.events[0].id.to_string()).await;

    assert!(matches!(result, Err(DeleteReviewEventError::Port(_))));
}

#[tokio::test]
async fn events_can_be_added_edited_rated_and_deleted_in_turn() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    let added = add(&fx, GUEST, &created, later_service_event()).await;
    let second = added.review.events[1].id;

    let edited = fx
        .update_review_event()
        .call(
            GUEST.acting(),
            &second.to_string(),
            RawEventInput {
                outcome: "inquiry_only".to_string(),
                occurred_on: "2026-10-02".to_string(),
                ..reservation_event()
            },
        )
        .await
        .unwrap();
    let rated = fx
        .update_review_rating()
        .call(GUEST.acting(), &created.review.id.to_string(), Some(4))
        .await
        .unwrap();
    let remaining = remove(&fx, GUEST, &second.to_string())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(edited.review.events.len(), 2);
    assert_eq!(rated.review.rating.map(|rating| rating.value()), Some(4));
    assert_eq!(remaining.review.events.len(), 1);
}
