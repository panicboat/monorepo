use std::sync::Arc;

use domain::identity::values::Role;
use domain::profile::values::ProfileId;
use domain::review::entities::{NewReview, Review};
use domain::review::policies::attachment;
use domain::review::values::{EventId, EventInput, Rating, RawEventInput, ReviewId};

use super::review_write::{GUEST_ONLY, WriteError, media_ids, present, today_in_japan};
use crate::media::use_cases::SelectOwnedMediaIds;
use crate::profile::use_cases::{ActingProfile, GetVisibleRole, SameAccount};
use crate::review::ports::ReviewRepository;
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView};
use crate::shared::{Clock, PortError};

const TARGET_NOT_CAST: &str = "Target must be a cast";
const OWN_ACCOUNT_TARGET: &str = "Cannot review a profile of your own account";

#[derive(Debug, thiserror::Error)]
pub enum CreateReviewError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<WriteError> for CreateReviewError {
    fn from(error: WriteError) -> CreateReviewError {
        match error {
            WriteError::Forbidden(message) => CreateReviewError::Forbidden(message),
            WriteError::Invalid(message) => CreateReviewError::Invalid(message),
            WriteError::Port(error) => CreateReviewError::Port(error),
        }
    }
}

pub struct CreateReview {
    guest: Arc<AuthorizeGuest>,
    role: Arc<GetVisibleRole>,
    same_account: Arc<SameAccount>,
    owned_media: Arc<SelectOwnedMediaIds>,
    reviews: Arc<dyn ReviewRepository>,
    present: Arc<PresentReviews>,
    clock: Arc<dyn Clock>,
}

impl CreateReview {
    pub fn new(
        guest: Arc<AuthorizeGuest>,
        role: Arc<GetVisibleRole>,
        same_account: Arc<SameAccount>,
        owned_media: Arc<SelectOwnedMediaIds>,
        reviews: Arc<dyn ReviewRepository>,
        present: Arc<PresentReviews>,
        clock: Arc<dyn Clock>,
    ) -> CreateReview {
        CreateReview {
            guest,
            role,
            same_account,
            owned_media,
            reviews,
            present,
            clock,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        target_profile_id: &str,
        rating: Option<i32>,
        event: RawEventInput,
    ) -> Result<ReviewView, CreateReviewError> {
        if !self.guest.call(acting.account).await? {
            return Err(CreateReviewError::Forbidden(GUEST_ONLY));
        }
        let rating = rating
            .map(Rating::new)
            .transpose()
            .map_err(WriteError::from)?;
        let Some(target) = self.cast(target_profile_id).await? else {
            return Err(WriteError::invalid(TARGET_NOT_CAST).into());
        };
        if self.same_account.call(acting.profile, target).await? {
            return Err(WriteError::invalid(OWN_ACCOUNT_TARGET).into());
        }
        let now = self.clock.now();
        let input = EventInput::new(event, today_in_japan(now)).map_err(WriteError::from)?;
        let requested = media_ids(&input);
        let owned = self.owned_media.call(acting.profile, &requested).await?;
        attachment::check(acting.profile, acting.profile, &requested, &[], &owned)
            .map_err(WriteError::from)?;
        let review = Review::create(
            NewReview {
                id: ReviewId::generate(),
                event_id: EventId::generate(),
                author_account: acting.account,
                author_profile: acting.profile,
                target_profile: target,
                rating,
                event: input,
            },
            now,
        );
        let stored = self.reviews.create(&review).await?;
        Ok(present(&self.present, stored, acting.account).await?)
    }

    async fn cast(&self, profile_id: &str) -> Result<Option<ProfileId>, PortError> {
        let Some(profile) = ProfileId::parse(profile_id) else {
            return Ok(None);
        };
        let role = self.role.call(profile).await?;
        Ok((role == Some(Role::Cast)).then_some(profile))
    }
}
