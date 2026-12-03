use std::sync::atomic::Ordering;

use application::review::use_cases::{ReviewView, UpdateReviewRatingError};
use chrono::Duration;
use domain::review::entities::Review;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, create_by,
    reservation_event, review,
};

async fn rate(
    fx: &Fixture,
    actor: Actor,
    review_id: &str,
    rating: Option<i32>,
) -> Result<ReviewView, UpdateReviewRatingError> {
    fx.update_review_rating()
        .call(actor.acting(), review_id, rating)
        .await
}

fn rating_of(view: &ReviewView) -> Option<i16> {
    view.review.rating.map(|rating| rating.value())
}

fn assert_invalid(result: Result<ReviewView, UpdateReviewRatingError>, message: &str) {
    match result {
        Err(UpdateReviewRatingError::Invalid(actual)) => assert_eq!(actual, message),
        other => panic!("expected Invalid({message}), got {other:?}"),
    }
}

fn stored_review(fx: &Fixture, author: Actor) -> Review {
    fx.reviews.insert(review(1, author, OPEN_CAST))
}

#[tokio::test]
async fn rating_changes_and_clears() {
    let mut fx = Fixture::new();
    let created = fx
        .create_review()
        .call(
            GUEST.acting(),
            OPEN_CAST.profile,
            Some(2),
            reservation_event(),
        )
        .await
        .unwrap();
    let id = created.review.id.to_string();
    fx.now += Duration::minutes(5);

    let changed = rate(&fx, GUEST, &id, Some(5)).await.unwrap();
    let cleared = rate(&fx, GUEST, &id, None).await.unwrap();

    assert_eq!(rating_of(&changed), Some(5));
    assert_eq!(changed.review.updated_at, fx.now);
    assert_eq!(
        changed.review.last_activity_at,
        created.review.last_activity_at
    );
    assert!(changed.is_mine);
    assert_eq!(rating_of(&cleared), None);
    assert_eq!(fx.reviews.stored(created.review.id), Some(cleared.review));
}

#[tokio::test]
async fn author_can_rate_from_other_profile_of_same_account_and_another_account_cannot() {
    let fx = Fixture::new();
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;
    let id = created.review.id.to_string();

    let rated = rate(&fx, LOCKED_GUEST_ALT, &id, Some(5)).await.unwrap();
    let refused = rate(&fx, VIEWER, &id, Some(1)).await;

    assert_eq!(rating_of(&rated), Some(5));
    assert!(matches!(
        refused,
        Err(UpdateReviewRatingError::Forbidden("Not the author"))
    ));
    let stored = fx.reviews.stored(created.review.id).unwrap();
    assert_eq!(stored.rating.map(|rating| rating.value()), Some(5));
}

#[tokio::test]
async fn rating_rejects_non_guest_first() {
    let fx = Fixture::new();

    let result = rate(&fx, OPEN_CAST, "abc", Some(9)).await;

    assert!(matches!(
        result,
        Err(UpdateReviewRatingError::Forbidden("Guest only"))
    ));
}

#[tokio::test]
async fn rating_reports_an_unknown_review_before_the_range() {
    let fx = Fixture::new();

    for id in ["abc", "0190a000-0000-7000-8000-000000009999"] {
        assert_invalid(rate(&fx, GUEST, id, Some(9)).await, "Review not found");
    }
}

#[tokio::test]
async fn rating_checks_the_author_before_the_range() {
    let fx = Fixture::new();
    let stored = stored_review(&fx, GUEST);

    let result = rate(&fx, VIEWER, &stored.id.to_string(), Some(9)).await;

    assert!(matches!(
        result,
        Err(UpdateReviewRatingError::Forbidden("Not the author"))
    ));
}

#[tokio::test]
async fn rating_out_of_range_keeps_the_stored_review() {
    let fx = Fixture::new();
    let stored = stored_review(&fx, GUEST);

    for rating in [0, 6] {
        let result = rate(&fx, GUEST, &stored.id.to_string(), Some(rating)).await;

        assert_invalid(result, "Rating must be 1..5");
    }
    assert_eq!(fx.reviews.stored(stored.id), Some(stored));
}

#[tokio::test]
async fn author_can_rate_a_review_whose_cast_is_disabled() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.disable(OPEN_CAST);

    let rated = rate(&fx, GUEST, &created.review.id.to_string(), Some(4))
        .await
        .unwrap();

    assert_eq!(rating_of(&rated), Some(4));
    assert_eq!(rated.target, None);
}

#[tokio::test]
async fn rating_reports_a_failed_write_as_port() {
    let fx = Fixture::new();
    let stored = stored_review(&fx, GUEST);
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = rate(&fx, GUEST, &stored.id.to_string(), Some(3)).await;

    assert!(matches!(result, Err(UpdateReviewRatingError::Port(_))));
}
