use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::policies::attachment;
use domain::review::values::{EventId, EventInput, RawEventInput};

use super::review_write::{
    EVENT_NOT_FOUND, GUEST_ONLY, WriteError, media_ids, present, today_in_japan, written,
};
use crate::media::use_cases::{DiscardDetachedMedia, SelectOwnedMediaIds};
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, ReviewKey, ReviewRepository};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView};
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum UpdateReviewEventError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteError> for UpdateReviewEventError {
    fn from(error: WriteError) -> UpdateReviewEventError {
        match error {
            WriteError::Forbidden(message) => UpdateReviewEventError::Forbidden(message),
            WriteError::Invalid(message) => UpdateReviewEventError::Invalid(message),
            WriteError::Port(error) => UpdateReviewEventError::Port(error),
        }
    }
}

pub struct UpdateReviewEvent {
    guest: Arc<AuthorizeGuest>,
    owned_media: Arc<SelectOwnedMediaIds>,
    reviews: Arc<dyn ReviewRepository>,
    discard: Arc<DiscardDetachedMedia>,
    present: Arc<PresentReviews>,
    clock: Arc<dyn Clock>,
}

impl UpdateReviewEvent {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        owned_media: Arc<SelectOwnedMediaIds>,
        reviews: Arc<dyn ReviewRepository>,
        discard: Arc<DiscardDetachedMedia>,
        present: Arc<PresentReviews>,
        clock: Arc<dyn Clock>,
    ) -> UpdateReviewEvent {
        UpdateReviewEvent {
            guest,
            owned_media,
            reviews,
            discard,
            present,
            clock,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        event_id: &str,
        event: RawEventInput,
    ) -> Result<ReviewView, UpdateReviewEventError> {
        if !self.guest.call(acting.account).await? {
            return Err(UpdateReviewEventError::Forbidden(GUEST_ONLY));
        }
        let now = self.clock.now();
        let input = EventInput::new(event, today_in_japan(now)).map_err(WriteError::from)?;
        let id = EventId::parse(event_id).ok_or_else(|| WriteError::invalid(EVENT_NOT_FOUND))?;
        let requested = media_ids(&input);
        let owned = self.owned_media.call(acting.profile, &requested).await?;
        let key = ReviewKey::Event(id);
        let mut detached = Vec::new();
        let updated = self
            .reviews
            .update(key, &mut |review: &mut Review| {
                review.ensure_author(acting.account)?;
                let attached = review.attached_media(id);
                attachment::check(
                    acting.profile,
                    review.author_profile,
                    &requested,
                    &attached,
                    &owned,
                )?;
                detached = review.update_event(id, input.clone(), now);
                Ok(Decision::Save)
            })
            .await
            .map_err(|error| WriteError::from_update(error, key))?;
        self.discard.call(&detached).await?;
        Ok(present(&self.present, written(updated), acting.account).await?)
    }
}
