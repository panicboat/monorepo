use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::policies::attachment;
use domain::review::values::{EventId, EventInput, RawEventInput, ReviewId};

use super::review_write::{
    GUEST_ONLY, REVIEW_NOT_FOUND, WriteError, media_ids, present, today_in_japan, written,
};
use crate::media::use_cases::SelectOwnedMediaIds;
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, ReviewKey, ReviewRepository};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView};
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

impl From<WriteError> for AddReviewEventError {
    fn from(error: WriteError) -> AddReviewEventError {
        match error {
            WriteError::Forbidden(message) => AddReviewEventError::Forbidden(message),
            WriteError::Invalid(message) => AddReviewEventError::Invalid(message),
            WriteError::Port(error) => AddReviewEventError::Port(error),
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
        let input = EventInput::new(event, today_in_japan(now)).map_err(WriteError::from)?;
        if !self.guest.call(acting.account).await? {
            return Err(AddReviewEventError::Forbidden(GUEST_ONLY));
        }
        let id = ReviewId::parse(review_id).ok_or_else(|| WriteError::invalid(REVIEW_NOT_FOUND))?;
        let requested = media_ids(&input);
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
            .map_err(|error| WriteError::from_update(error, key))?;
        Ok(present(&self.present, written(updated), acting.account).await?)
    }
}
