use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use domain::identity::values::AccountId;
use domain::media::values::MediaId;
use domain::review::entities::Review;
use domain::review::values::{EventInput, ReviewRejection};

use crate::review::ports::{ReviewKey, UpdateError, Updated};
use crate::review::use_cases::{PresentReviews, ReviewView, Viewer};
use crate::shared::PortError;

pub(super) const GUEST_ONLY: &str = "Guest only";
pub(super) const REVIEW_NOT_FOUND: &str = "Review not found";
pub(super) const EVENT_NOT_FOUND: &str = "Event not found";
const NOT_THE_AUTHOR: &str = "Not the author";
const JAPAN_OFFSET_SECONDS: i32 = 9 * 3600;

pub(super) enum WriteError {
    Forbidden(&'static str),
    Invalid(String),
    Port(PortError),
}

impl WriteError {
    pub(super) fn invalid(message: &str) -> WriteError {
        WriteError::Invalid(message.to_string())
    }

    pub(super) fn from_update(error: UpdateError, key: ReviewKey) -> WriteError {
        match error {
            UpdateError::NotFound => WriteError::invalid(match key {
                ReviewKey::Review(_) => REVIEW_NOT_FOUND,
                ReviewKey::Event(_) => EVENT_NOT_FOUND,
            }),
            UpdateError::Rejected(rejection) => rejection.into(),
            UpdateError::Port(error) => WriteError::Port(error),
        }
    }
}

impl From<ReviewRejection> for WriteError {
    fn from(rejection: ReviewRejection) -> WriteError {
        match rejection {
            ReviewRejection::NotAuthor => WriteError::Forbidden(NOT_THE_AUTHOR),
            other => WriteError::Invalid(other.to_string()),
        }
    }
}

pub(super) fn today_in_japan(now: DateTime<Utc>) -> NaiveDate {
    let japan = FixedOffset::east_opt(JAPAN_OFFSET_SECONDS).expect("nine hours is a valid offset");
    now.with_timezone(&japan).date_naive()
}

pub(super) fn media_ids(input: &EventInput) -> Vec<MediaId> {
    input.media.iter().map(|item| item.id).collect()
}

pub(super) fn written(updated: Updated) -> Review {
    // The changes behind this answer only Decision::Save, so Kept and Deleted never arrive.
    match updated {
        Updated::Saved(review) | Updated::Kept(review) | Updated::Deleted(review) => review,
    }
}

pub(super) async fn present(
    presenter: &PresentReviews,
    review: Review,
    account: AccountId,
) -> Result<ReviewView, PortError> {
    let viewer = Viewer {
        account,
        profile: None,
    };
    let mut views = presenter.call(vec![review], viewer).await?;
    Ok(views
        .pop()
        .expect("PresentReviews answers one view per review"))
}
