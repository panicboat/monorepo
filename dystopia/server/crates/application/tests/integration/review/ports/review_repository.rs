use application::review::ports::{ReviewKey, UpdateError, Updated, WriteFailure};
use application::shared::PortError;
use domain::review::values::ReviewRejection;

use crate::review::support::{GUEST, OPEN_CAST, event_id, review, review_id};

#[test]
fn into_stored_answers_the_review_unless_it_was_deleted() {
    let stored = review(1, GUEST, OPEN_CAST);

    assert_eq!(
        Updated::Saved(stored.clone()).into_stored(),
        Some(stored.clone())
    );
    assert_eq!(
        Updated::Kept(stored.clone()).into_stored(),
        Some(stored.clone())
    );
    assert_eq!(Updated::Deleted(stored).into_stored(), None);
}

#[test]
fn not_found_names_the_kind_of_key() {
    assert_eq!(
        ReviewKey::Review(review_id(1)).not_found(),
        "Review not found"
    );
    assert_eq!(ReviewKey::Event(event_id(1)).not_found(), "Event not found");
}

#[test]
fn into_failure_maps_each_update_error() {
    let key = ReviewKey::Event(event_id(1));

    assert!(matches!(
        UpdateError::NotFound.into_failure(key),
        WriteFailure::Invalid(message) if message == "Event not found"
    ));
    assert!(matches!(
        UpdateError::Rejected(ReviewRejection::NotAuthor).into_failure(key),
        WriteFailure::Forbidden("Not the author")
    ));
    assert!(matches!(
        UpdateError::Rejected(ReviewRejection::MediaNotOwned).into_failure(key),
        WriteFailure::Invalid(message) if message == "Only media the acting profile uploaded can be attached"
    ));
    assert!(matches!(
        UpdateError::Port(PortError::new("the connection closed")).into_failure(key),
        WriteFailure::Port(_)
    ));
}
