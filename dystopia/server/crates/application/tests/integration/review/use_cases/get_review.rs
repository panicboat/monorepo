use std::sync::atomic::Ordering;

use application::review::use_cases::{GetReview, GetReviewError, ReviewView};
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER,
};

async fn read(fx: &Fixture, who: Actor, id: &str) -> Result<ReviewView, GetReviewError> {
    fx.get_review().call(who.acting(), id).await
}

async fn read_id(fx: &Fixture, who: Actor, id: ReviewId) -> Result<ReviewId, GetReviewError> {
    read(fx, who, &id.to_string())
        .await
        .map(|view| view.review.id)
}

fn assert_not_found(result: Result<ReviewId, GetReviewError>) {
    assert!(
        matches!(&result, Err(GetReviewError::Invalid(message)) if message == "Review not found"),
        "{result:?}"
    );
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn get_review_future_is_send() {
    let fx = Fixture::new();
    let use_case: GetReview = fx.get_review();

    assert_send(use_case.call(VIEWER.acting(), "0190a000-0000-7000-8000-000000001001"));
}

#[tokio::test]
async fn get_review_returns_a_review_one_of_the_lists_would_show() {
    let fx = Fixture::new();
    let about_open = fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 0);
    let plain = fx.write(2, GUEST, OPEN_CAST, None, 0);

    assert_eq!(read_id(&fx, VIEWER, about_open).await.unwrap(), about_open);
    assert_eq!(read_id(&fx, VIEWER, plain).await.unwrap(), plain);
}

#[tokio::test]
async fn get_review_rejects_a_review_behind_a_lock_until_the_viewer_follows() {
    let fx = Fixture::new();
    let from_guest = fx.write(1, GUEST, LOCKED_CAST, None, 0);
    let from_locked_guest = fx.write(2, LOCKED_GUEST, LOCKED_CAST, None, 0);

    assert_not_found(read_id(&fx, VIEWER, from_guest).await);
    assert_not_found(read_id(&fx, VIEWER, from_locked_guest).await);

    fx.follow(VIEWER, LOCKED_GUEST);
    assert_not_found(read_id(&fx, VIEWER, from_locked_guest).await);

    fx.follow(VIEWER, LOCKED_CAST);
    assert_eq!(read_id(&fx, VIEWER, from_guest).await.unwrap(), from_guest);
}

#[tokio::test]
async fn get_review_opens_for_target_cast_only_while_active() {
    let fx = Fixture::new();
    let id = fx.write(1, GUEST, LOCKED_CAST, None, 0);

    assert_eq!(read_id(&fx, LOCKED_CAST, id).await.unwrap(), id);

    fx.disable(LOCKED_CAST);

    assert_eq!(read_id(&fx, VIEWER, id).await.unwrap(), id);
    assert_not_found(read_id(&fx, LOCKED_CAST, id).await);
}

#[tokio::test]
async fn get_review_opens_to_the_author_account_from_any_profile_even_when_the_target_is_gone() {
    let fx = Fixture::new();
    let id = fx.write(1, LOCKED_GUEST, LOCKED_CAST, None, 0);

    assert_eq!(read_id(&fx, LOCKED_GUEST, id).await.unwrap(), id);
    assert_eq!(read_id(&fx, LOCKED_GUEST_ALT, id).await.unwrap(), id);

    fx.disable(LOCKED_CAST);
    fx.disable(LOCKED_GUEST);

    assert_eq!(read_id(&fx, LOCKED_GUEST_ALT, id).await.unwrap(), id);
}

#[tokio::test]
async fn get_review_presents_for_the_acting_profile() {
    let fx = Fixture::new();
    let id = fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 0);

    let masked = read(&fx, VIEWER, &id.to_string()).await.unwrap();
    assert!(masked.author_hidden);

    fx.follow(VIEWER, LOCKED_GUEST);
    let shown = read(&fx, VIEWER, &id.to_string()).await.unwrap();

    assert_eq!(
        shown.author.map(|author| author.profile_id),
        Some(LOCKED_GUEST.profile_id())
    );
    assert!(!shown.is_mine);
}

#[tokio::test]
async fn get_review_reads_an_uppercase_id() {
    let fx = Fixture::new();
    let id = fx.write(1, GUEST, OPEN_CAST, None, 0);

    let view = read(&fx, VIEWER, &id.to_string().to_uppercase())
        .await
        .unwrap();

    assert_eq!(view.review.id, id);
}

#[tokio::test]
async fn get_review_rejects_a_malformed_or_unknown_id() {
    let fx = Fixture::new();

    for id in ["not-a-uuid", "", "0190a000-0000-7000-8000-000000001999"] {
        let result = read(&fx, GUEST, id).await.map(|view| view.review.id);
        assert_not_found(result);
    }
}

#[tokio::test]
async fn get_review_passes_on_a_port_error() {
    let fx = Fixture::new();
    let id = fx.write(1, GUEST, OPEN_CAST, None, 0);
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = read(&fx, VIEWER, &id.to_string()).await;

    assert!(matches!(result, Err(GetReviewError::Port(_))), "{result:?}");
}
