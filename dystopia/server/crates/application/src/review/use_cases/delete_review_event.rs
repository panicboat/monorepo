use std::sync::Arc;

use domain::review::entities::{Removal, Review};
use domain::review::values::EventId;

use crate::media::use_cases::DiscardDetachedMedia;
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, EVENT_NOT_FOUND, ReviewKey, ReviewRepository, WriteFailure};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView, Viewer};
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

impl From<WriteFailure> for DeleteReviewEventError {
    fn from(failure: WriteFailure) -> DeleteReviewEventError {
        match failure {
            WriteFailure::Forbidden(message) => DeleteReviewEventError::Forbidden(message),
            WriteFailure::Invalid(message) => DeleteReviewEventError::Invalid(message),
            WriteFailure::Port(error) => DeleteReviewEventError::Port(error),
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
            return Err(DeleteReviewEventError::Forbidden(
                AuthorizeGuest::GUEST_ONLY,
            ));
        }
        let id = EventId::parse(event_id)
            .ok_or_else(|| DeleteReviewEventError::Invalid(EVENT_NOT_FOUND.to_string()))?;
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
            .map_err(|error| error.into_failure(key))?;
        self.discard.call(&detached).await?;
        let Some(review) = updated.into_stored() else {
            return Ok(None);
        };
        let viewer = Viewer {
            account: acting.account,
            profile: None,
        };
        Ok(Some(self.present.one(review, viewer).await?))
    }
}
