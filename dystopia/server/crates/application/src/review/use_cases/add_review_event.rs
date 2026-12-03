use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::policies::attachment;
use domain::review::values::{EventId, EventInput, RawEventInput, ReviewId};
use domain::shared::japan_date;

use crate::media::use_cases::SelectOwnedMediaIds;
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, REVIEW_NOT_FOUND, ReviewKey, ReviewRepository, WriteFailure};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView, Viewer};
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum AddReviewEventError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteFailure> for AddReviewEventError {
    fn from(failure: WriteFailure) -> AddReviewEventError {
        match failure {
            WriteFailure::Forbidden(message) => AddReviewEventError::Forbidden(message),
            WriteFailure::Invalid(message) => AddReviewEventError::Invalid(message),
            WriteFailure::Port(error) => AddReviewEventError::Port(error),
        }
    }
}

pub struct AddReviewEvent {
    guest: Arc<AuthorizeGuest>,
    owned_media: Arc<SelectOwnedMediaIds>,
    reviews: Arc<dyn ReviewRepository>,
    present: Arc<PresentReviews>,
    clock: Arc<dyn Clock>,
}

impl AddReviewEvent {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        owned_media: Arc<SelectOwnedMediaIds>,
        reviews: Arc<dyn ReviewRepository>,
        present: Arc<PresentReviews>,
        clock: Arc<dyn Clock>,
    ) -> AddReviewEvent {
        AddReviewEvent {
            guest,
            owned_media,
            reviews,
            present,
            clock,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        review_id: &str,
        event: RawEventInput,
    ) -> Result<ReviewView, AddReviewEventError> {
        let now = self.clock.now();
        let input = EventInput::new(event, japan_date(now)).map_err(WriteFailure::from)?;
        if !self.guest.call(acting.account).await? {
            return Err(AddReviewEventError::Forbidden(AuthorizeGuest::GUEST_ONLY));
        }
        let id = ReviewId::parse(review_id)
            .ok_or_else(|| AddReviewEventError::Invalid(REVIEW_NOT_FOUND.to_string()))?;
        let requested = input.media_ids();
        let owned = self.owned_media.call(acting.profile, &requested).await?;
        let event_id = EventId::generate();
        let key = ReviewKey::Review(id);
        let updated = self
            .reviews
            .update(key, &mut |review: &mut Review| {
                review.ensure_author(acting.account)?;
                attachment::check(
                    acting.profile,
                    review.author_profile,
                    &requested,
                    &[],
                    &owned,
                )?;
                review.add_event(event_id, input.clone(), now);
                Ok(Decision::Save)
            })
            .await
            .map_err(|error| error.into_failure(key))?;
        let Some(review) = updated.into_stored() else {
            return Err(AddReviewEventError::Invalid(key.not_found().to_string()));
        };
        let viewer = Viewer {
            account: acting.account,
            profile: None,
        };
        Ok(self.present.one(review, viewer).await?)
    }
}
