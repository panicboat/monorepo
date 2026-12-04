use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::values::{Rating, ReviewId};

use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, REVIEW_NOT_FOUND, ReviewKey, ReviewRepository, WriteFailure};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView, Viewer};
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum UpdateReviewRatingError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteFailure> for UpdateReviewRatingError {
    fn from(failure: WriteFailure) -> UpdateReviewRatingError {
        match failure {
            WriteFailure::Forbidden(message) => UpdateReviewRatingError::Forbidden(message),
            WriteFailure::Invalid(message) => UpdateReviewRatingError::Invalid(message),
            WriteFailure::Port(error) => UpdateReviewRatingError::Port(error),
        }
    }
}

pub struct UpdateReviewRating {
    guest: Arc<AuthorizeGuest>,
    reviews: Arc<dyn ReviewRepository>,
    present: Arc<PresentReviews>,
    clock: Arc<dyn Clock>,
}

impl UpdateReviewRating {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        reviews: Arc<dyn ReviewRepository>,
        present: Arc<PresentReviews>,
        clock: Arc<dyn Clock>,
    ) -> UpdateReviewRating {
        UpdateReviewRating {
            guest,
            reviews,
            present,
            clock,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        review_id: &str,
        rating: Option<i32>,
    ) -> Result<ReviewView, UpdateReviewRatingError> {
        if !self.guest.call(acting.account).await? {
            return Err(UpdateReviewRatingError::Forbidden(
                AuthorizeGuest::GUEST_ONLY,
            ));
        }
        let id = ReviewId::parse(review_id)
            .ok_or_else(|| UpdateReviewRatingError::Invalid(REVIEW_NOT_FOUND.to_string()))?;
        let key = ReviewKey::Review(id);
        let now = self.clock.now();
        let updated = self
            .reviews
            .update(key, &mut |review: &mut Review| {
                review.ensure_author(acting.account)?;
                let rating = rating.map(Rating::new).transpose()?;
                review.set_rating(rating, now);
                Ok(Decision::Save)
            })
            .await
            .map_err(|error| error.into_failure(key))?;
        let Some(review) = updated.into_stored() else {
            return Err(UpdateReviewRatingError::Invalid(
                key.not_found().to_string(),
            ));
        };
        let viewer = Viewer {
            account: acting.account,
            profile: None,
        };
        Ok(self.present.one(review, viewer).await?)
    }
}
