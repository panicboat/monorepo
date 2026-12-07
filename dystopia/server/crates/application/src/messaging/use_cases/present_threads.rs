use std::collections::HashMap;
use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::messaging::ports::{Message, MessagingRepository, Thread};
use crate::profile::use_cases::{ProfileSummary, SummarizeProfiles};
use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadView {
    pub thread: Thread,
    pub counterpart: Option<ProfileSummary>,
    pub hidden_sender: Option<ProfileId>,
    pub last_message: Option<Message>,
    pub unread_count: i32,
}

pub struct PresentThreads {
    messages: Arc<dyn MessagingRepository>,
    summarize: Arc<SummarizeProfiles>,
}

impl PresentThreads {
    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        summarize: Arc<SummarizeProfiles>,
    ) -> PresentThreads {
        PresentThreads {
            messages,
            summarize,
        }
    }

    pub async fn many(
        &self,
        viewer: ProfileId,
        threads: Vec<Thread>,
    ) -> Result<Vec<ThreadView>, PortError> {
        let counterparts: Vec<ProfileId> = threads
            .iter()
            .filter_map(|thread| thread.counterpart_of(viewer))
            .collect();
        let summaries = self.summarize.call(&counterparts).await?;
        let mut views = Vec::with_capacity(threads.len());
        for thread in threads {
            views.push(self.view(viewer, thread, &summaries).await?);
        }
        Ok(views)
    }

    pub async fn one(&self, viewer: ProfileId, thread: Thread) -> Result<ThreadView, PortError> {
        let counterpart = thread.counterpart_of(viewer);
        let summaries = self.summarize.call(counterpart.as_slice()).await?;
        self.view(viewer, thread, &summaries).await
    }

    async fn view(
        &self,
        viewer: ProfileId,
        thread: Thread,
        summaries: &HashMap<ProfileId, ProfileSummary>,
    ) -> Result<ThreadView, PortError> {
        let counterpart_id = thread.counterpart_of(viewer);
        let counterpart = counterpart_id.and_then(|id| summaries.get(&id).cloned());
        let hidden_sender = counterpart_id.filter(|_| counterpart.is_none());
        let last_message = self.messages.last_message(thread.id).await?;
        let unread_count = if counterpart.is_some() {
            self.messages.unread_count(thread.id, viewer).await?
        } else {
            0
        };
        Ok(ThreadView {
            thread,
            counterpart,
            hidden_sender,
            last_message,
            unread_count,
        })
    }
}
