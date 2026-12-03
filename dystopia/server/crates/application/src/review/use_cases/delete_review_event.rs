use std::sync::Arc;

use domain::review::entities::{Removal, Review};
use domain::review::values::EventId;

use super::review_write::{EVENT_NOT_FOUND, GUEST_ONLY, WriteError, present};
use crate::media::use_cases::DiscardDetachedMedia;
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, ReviewKey, ReviewRepository, Updated};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView};
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum DeleteReviewEventError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteError> for DeleteReviewEventError {
    fn from(error: WriteError) -> DeleteReviewEventError {
        match error {
            WriteError::Forbidden(message) => DeleteReviewEventError::Forbidden(message),
            WriteError::Invalid(message) => DeleteReviewEventError::Invalid(message),
            WriteError::Port(error) => DeleteReviewEventError::Port(error),
        }
    }
}

pub struct DeleteReviewEvent {
    guest: Arc<AuthorizeGuest>,
    reviews: Arc<dyn ReviewRepository>,
    discard: Arc<DiscardDetachedMedia>,
    present: Arc<PresentReviews>,
    clock: Arc<dyn Clock>,
}

impl DeleteReviewEvent {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        reviews: Arc<dyn ReviewRepository>,
        discard: Arc<DiscardDetachedMedia>,
        present: Arc<PresentReviews>,
        clock: Arc<dyn Clock>,
    ) -> DeleteReviewEvent {
        DeleteReviewEvent {
            guest,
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
    ) -> Result<Option<ReviewView>, DeleteReviewEventError> {
        if !self.guest.call(acting.account).await? {
            return Err(DeleteReviewEventError::Forbidden(GUEST_ONLY));
        }
        let id = EventId::parse(event_id).ok_or_else(|| WriteError::invalid(EVENT_NOT_FOUND))?;
        let key = ReviewKey::Event(id);
        let now = self.clock.now();
        let mut detached = Vec::new();
        let updated = self
            .reviews
            .update(key, &mut |review: &mut Review| {
                review.ensure_author(acting.account)?;
                Ok(match review.remove_event(id, now) {
                    Removal::Event { detached: ids } => {
                        detached = ids;
                        Decision::Save
                    }
                    Removal::Review { detached: ids } => {
                        detached = ids;
                        Decision::Delete
                    }
                })
            })
            .await
            .map_err(|error| WriteError::from_update(error, key))?;
        self.discard.call(&detached).await?;
        match updated {
            Updated::Saved(review) | Updated::Kept(review) => {
                Ok(Some(present(&self.present, review, acting.account).await?))
            }
            Updated::Deleted(_) => Ok(None),
        }
    }
}
