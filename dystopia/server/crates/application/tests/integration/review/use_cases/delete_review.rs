use std::sync::atomic::Ordering;

use application::review::use_cases::DeleteReviewError;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, attaching, create_by,
    media_id, reservation_event, service_event,
};

async fn delete(fx: &Fixture, actor: Actor, review_id: &str) -> Result<(), DeleteReviewError> {
    fx.delete_review().call(actor.acting(), review_id).await
}

#[tokio::test]
async fn author_deletes_a_rated_review_and_another_account_cannot() {
    let fx = Fixture::new();
    let created = fx
        .create_review()
        .call(
            GUEST.acting(),
            OPEN_CAST.profile,
            Some(5),
            reservation_event(),
        )
        .await
        .unwrap();
    let id = created.review.id.to_string();

    let refused = delete(&fx, VIEWER, &id).await;
    assert!(matches!(
        refused,
        Err(DeleteReviewError::Forbidden("Not the author"))
    ));
    assert!(fx.reviews.stored(created.review.id).is_some());

    delete(&fx, GUEST, &id).await.unwrap();

    assert_eq!(fx.reviews.stored(created.review.id), None);
}

#[tokio::test]
async fn author_deletes_from_other_profile_of_same_account() {
    let fx = Fixture::new();
    let created = create_by(&fx, LOCKED_GUEST, reservation_event()).await;

    delete(&fx, LOCKED_GUEST_ALT, &created.review.id.to_string())
        .await
        .unwrap();

    assert_eq!(fx.reviews.stored(created.review.id), None);
}

#[tokio::test]
async fn author_deletes_a_review_whose_cast_is_gone() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.disable(OPEN_CAST);

    delete(&fx, GUEST, &created.review.id.to_string())
        .await
        .unwrap();

    assert_eq!(fx.reviews.stored(created.review.id), None);
}

#[tokio::test]
async fn delete_discards_the_media_of_every_event_after_the_write() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    fx.upload_media(GUEST, media_id(2));
    let created = create_by(
        &fx,
        GUEST,
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;
    fx.add_review_event()
        .call(
            GUEST.acting(),
            &created.review.id.to_string(),
            attaching(service_event(), &[(media_id(2), "video")]),
        )
        .await
        .unwrap();

    delete(&fx, GUEST, &created.review.id.to_string())
        .await
        .unwrap();

    assert!(!fx.media_exists(media_id(1)));
    assert!(!fx.media_exists(media_id(2)));
}

#[tokio::test]
async fn delete_rejects_non_guest_first() {
    let fx = Fixture::new();

    let result = delete(&fx, OPEN_CAST, "abc").await;

    assert!(matches!(
        result,
        Err(DeleteReviewError::Forbidden("Guest only"))
    ));
}

#[tokio::test]
async fn delete_reports_an_unknown_review() {
    let fx = Fixture::new();

    for id in ["abc", "0190a000-0000-7000-8000-000000009999"] {
        match delete(&fx, GUEST, id).await {
            Err(DeleteReviewError::Invalid(message)) => assert_eq!(message, "Review not found"),
            other => panic!("expected Review not found, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn delete_keeps_the_media_when_the_write_fails() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = create_by(
        &fx,
        GUEST,
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = delete(&fx, GUEST, &created.review.id.to_string()).await;

    assert!(matches!(result, Err(DeleteReviewError::Port(_))));
    assert!(fx.media_exists(media_id(1)));
}
