use std::sync::Arc;

use domain::review::entities::Review;
use domain::review::policies::attachment;
use domain::review::values::{EventId, EventInput, RawEventInput};
use domain::shared::japan_date;

use crate::media::use_cases::{DiscardDetachedMedia, SelectOwnedMediaIds};
use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{Decision, EVENT_NOT_FOUND, ReviewKey, ReviewRepository, WriteFailure};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView, Viewer};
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

impl From<WriteFailure> for UpdateReviewEventError {
    fn from(failure: WriteFailure) -> UpdateReviewEventError {
        match failure {
            WriteFailure::Forbidden(message) => UpdateReviewEventError::Forbidden(message),
            WriteFailure::Invalid(message) => UpdateReviewEventError::Invalid(message),
            WriteFailure::Port(error) => UpdateReviewEventError::Port(error),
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
            return Err(UpdateReviewEventError::Forbidden(
                AuthorizeGuest::GUEST_ONLY,
            ));
        }
        let now = self.clock.now();
        let input = EventInput::new(event, japan_date(now)).map_err(WriteFailure::from)?;
        let id = EventId::parse(event_id)
            .ok_or_else(|| UpdateReviewEventError::Invalid(EVENT_NOT_FOUND.to_string()))?;
        let requested = input.media_ids();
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
            .map_err(|error| error.into_failure(key))?;
        self.discard.call(&detached).await?;
        let Some(review) = updated.into_stored() else {
            return Err(UpdateReviewEventError::Invalid(key.not_found().to_string()));
        };
        let viewer = Viewer {
            account: acting.account,
            profile: None,
        };
        Ok(self.present.one(review, viewer).await?)
    }
}
