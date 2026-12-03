use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::values::ReviewId;

use crate::profile::use_cases::{ActingProfile, ListVisibleProfileIds};
use crate::review::ports::{REVIEW_NOT_FOUND, ReviewRepository};
use crate::review::use_cases::{FilterVisibleReviews, PresentReviews, ReviewView, Viewer};
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum GetReviewError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetReview {
    reviews: Arc<dyn ReviewRepository>,
    visible: Arc<ListVisibleProfileIds>,
    filter: Arc<FilterVisibleReviews>,
    present: Arc<PresentReviews>,
}

impl GetReview {
    pub fn new(
        reviews: Arc<dyn ReviewRepository>,
        visible: Arc<ListVisibleProfileIds>,
        filter: Arc<FilterVisibleReviews>,
        present: Arc<PresentReviews>,
    ) -> GetReview {
        GetReview {
            reviews,
            visible,
            filter,
            present,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        review_id: &str,
    ) -> Result<ReviewView, GetReviewError> {
        let not_found = || GetReviewError::Invalid(REVIEW_NOT_FOUND.to_string());
        let id = ReviewId::parse(review_id).ok_or_else(not_found)?;
        let review = self.reviews.find(id).await?.ok_or_else(not_found)?;
        if !self.readable(&acting, &review).await? {
            return Err(not_found());
        }
        let viewer = Viewer {
            account: acting.account,
            profile: Some(acting.profile),
        };
        Ok(self.present.one(review, viewer).await?)
    }

    async fn readable(&self, acting: &ActingProfile, review: &Review) -> Result<bool, PortError> {
        if review.author_account == acting.account {
            return Ok(true);
        }
        if acting.profile == review.target_profile {
            return Ok(self
                .visible
                .call(&[review.target_profile])
                .await?
                .contains(&review.target_profile));
        }
        self.filter.readable(acting.profile, review).await
    }
}
