use std::sync::Arc;

use domain::messaging::policies::SendRestriction;
use domain::messaging::values::ThreadId;
use domain::profile::values::ProfileId;

use crate::messaging::ports::MessagingRepository;
use crate::messaging::use_cases::{CheckSendRestriction, PresentThreads, ThreadView};
use crate::shared::PortError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadSendRestriction {
    FollowRequired,
    Blocked,
    CounterpartUnavailable,
}

impl From<SendRestriction> for ThreadSendRestriction {
    fn from(restriction: SendRestriction) -> ThreadSendRestriction {
        match restriction {
            SendRestriction::FollowRequired => ThreadSendRestriction::FollowRequired,
            SendRestriction::Blocked => ThreadSendRestriction::Blocked,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadDetail {
    pub view: ThreadView,
    pub send_restriction: Option<ThreadSendRestriction>,
}

#[derive(Debug, thiserror::Error)]
pub enum GetThreadError {
    #[error("thread not found")]
    ThreadNotFound,
    #[error("viewer is not a thread participant")]
    Forbidden,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct GetThread {
    messages: Arc<dyn MessagingRepository>,
    present: Arc<PresentThreads>,
    restriction: Arc<CheckSendRestriction>,
}

impl GetThread {
    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        present: Arc<PresentThreads>,
        restriction: Arc<CheckSendRestriction>,
    ) -> GetThread {
        GetThread {
            messages,
            present,
            restriction,
        }
    }

    pub async fn call(
        &self,
        thread_id: &str,
        viewer: ProfileId,
    ) -> Result<ThreadDetail, GetThreadError> {
        let id = ThreadId::parse(thread_id).ok_or(GetThreadError::ThreadNotFound)?;
        let thread = self
            .messages
            .find_thread(id)
            .await?
            .ok_or(GetThreadError::ThreadNotFound)?;
        if !thread.includes(viewer) {
            return Err(GetThreadError::Forbidden);
        }
        let view = self
            .present
            .call(vec![thread], viewer)
            .await?
            .into_iter()
            .next()
            .expect("one thread is presented as one view");
        let send_restriction = match &view.counterpart {
            None => Some(ThreadSendRestriction::CounterpartUnavailable),
            Some(counterpart) => self
                .restriction
                .call(viewer, counterpart.profile_id)
                .await?
                .map(ThreadSendRestriction::from),
        };
        Ok(ThreadDetail {
            view,
            send_restriction,
        })
    }
}
