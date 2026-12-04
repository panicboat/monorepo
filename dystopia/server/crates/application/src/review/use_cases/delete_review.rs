use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::values::ReviewId;

use crate::media::use_cases::DiscardDetachedMedia;
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, REVIEW_NOT_FOUND, ReviewKey, ReviewRepository, WriteFailure};
use crate::review::use_cases::AuthorizeGuest;
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum DeleteReviewError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteFailure> for DeleteReviewError {
    fn from(failure: WriteFailure) -> DeleteReviewError {
        match failure {
            WriteFailure::Forbidden(message) => DeleteReviewError::Forbidden(message),
            WriteFailure::Invalid(message) => DeleteReviewError::Invalid(message),
            WriteFailure::Port(error) => DeleteReviewError::Port(error),
        }
    }
}

pub struct DeleteReview {
    guest: Arc<AuthorizeGuest>,
    reviews: Arc<dyn ReviewRepository>,
    discard: Arc<DiscardDetachedMedia>,
}

impl DeleteReview {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        reviews: Arc<dyn ReviewRepository>,
        discard: Arc<DiscardDetachedMedia>,
    ) -> DeleteReview {
        DeleteReview {
            guest,
            reviews,
            discard,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        review_id: &str,
    ) -> Result<(), DeleteReviewError> {
        if !self.guest.call(acting.account).await? {
            return Err(DeleteReviewError::Forbidden(AuthorizeGuest::GUEST_ONLY));
        }
        let id = ReviewId::parse(review_id)
            .ok_or_else(|| DeleteReviewError::Invalid(REVIEW_NOT_FOUND.to_string()))?;
        let key = ReviewKey::Review(id);
        let mut detached = Vec::new();
        self.reviews
            .update(key, &mut |review: &mut Review| {
                review.ensure_author(acting.account)?;
                detached = review.media_ids();
                Ok(Decision::Delete)
            })
            .await
            .map_err(|error| error.into_failure(key))?;
        self.discard.call(&detached).await?;
        Ok(())
    }
}
