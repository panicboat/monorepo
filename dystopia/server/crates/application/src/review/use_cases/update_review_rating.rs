use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::values::{Rating, ReviewId};

use super::review_write::{GUEST_ONLY, REVIEW_NOT_FOUND, WriteError, present, written};
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, ReviewKey, ReviewRepository};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView};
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

impl From<WriteError> for UpdateReviewRatingError {
    fn from(error: WriteError) -> UpdateReviewRatingError {
        match error {
            WriteError::Forbidden(message) => UpdateReviewRatingError::Forbidden(message),
            WriteError::Invalid(message) => UpdateReviewRatingError::Invalid(message),
            WriteError::Port(error) => UpdateReviewRatingError::Port(error),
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
            return Err(UpdateReviewRatingError::Forbidden(GUEST_ONLY));
        }
        let id = ReviewId::parse(review_id).ok_or_else(|| WriteError::invalid(REVIEW_NOT_FOUND))?;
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
            .map_err(|error| WriteError::from_update(error, key))?;
        Ok(present(&self.present, written(updated), acting.account).await?)
    }
}
