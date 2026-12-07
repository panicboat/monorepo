use std::sync::Arc;

use domain::messaging::policies::SendRestriction;
use domain::messaging::values::ThreadPair;
use domain::profile::values::ProfileId;

use crate::messaging::ports::MessagingRepository;
use crate::messaging::use_cases::{CheckSendRestriction, PresentThreads, ThreadView};
use crate::profile::use_cases::GetVisibleProfile;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum GetOrCreateThreadError {
    #[error("{0}")]
    RecipientUnresolved(&'static str),
    #[error("viewer == recipient")]
    SelfMessage,
    #[error("follow required")]
    FollowRequired,
    #[error("blocked")]
    Blocked,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetOrCreateThread {
    messages: Arc<dyn MessagingRepository>,
    profiles: Arc<GetVisibleProfile>,
    restriction: Arc<CheckSendRestriction>,
    present: Arc<PresentThreads>,
    clock: Arc<dyn Clock>,
}

impl GetOrCreateThread {
    const RECIPIENT_REQUIRED: &'static str = "recipient_profile_id required";
    const RECIPIENT_NOT_FOUND: &'static str = "recipient not found";

    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        profiles: Arc<GetVisibleProfile>,
        restriction: Arc<CheckSendRestriction>,
        present: Arc<PresentThreads>,
        clock: Arc<dyn Clock>,
    ) -> GetOrCreateThread {
        GetOrCreateThread {
            messages,
            profiles,
            restriction,
            present,
            clock,
        }
    }

    pub async fn call(
        &self,
        viewer: ProfileId,
        recipient: &str,
    ) -> Result<ThreadView, GetOrCreateThreadError> {
        if recipient.is_empty() {
            return Err(GetOrCreateThreadError::RecipientUnresolved(
                Self::RECIPIENT_REQUIRED,
            ));
        }
        let not_found = || GetOrCreateThreadError::RecipientUnresolved(Self::RECIPIENT_NOT_FOUND);
        let recipient = ProfileId::parse(recipient).ok_or_else(not_found)?;
        if viewer == recipient {
            return Err(GetOrCreateThreadError::SelfMessage);
        }
        if self.profiles.call(recipient).await?.is_none() {
            return Err(not_found());
        }
        match self.restriction.call(viewer, recipient).await? {
            Some(SendRestriction::Blocked) => return Err(GetOrCreateThreadError::Blocked),
            Some(SendRestriction::FollowRequired) => {
                return Err(GetOrCreateThreadError::FollowRequired);
            }
            None => {}
        }
        let thread = self
            .messages
            .upsert_thread(ThreadPair::new(viewer, recipient), self.clock.now())
            .await?;
        let view = self
            .present
            .call(vec![thread], viewer)
            .await?
            .into_iter()
            .next()
            .expect("one thread is presented as one view");
        Ok(view)
    }
}
