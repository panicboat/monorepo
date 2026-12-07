use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::messaging::ports::MessagingRepository;
use crate::messaging::use_cases::{
    GetTotalUnreadCount, GetTotalUnreadCountError, PresentThreads, ThreadView,
};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, PortError, page_limit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPage {
    pub threads: Vec<ThreadView>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
    pub total_unread_count: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum ListThreadsError {
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<GetTotalUnreadCountError> for ListThreadsError {
    fn from(error: GetTotalUnreadCountError) -> ListThreadsError {
        match error {
            GetTotalUnreadCountError::Port(error) => ListThreadsError::Port(error),
        }
    }
}

pub struct ListThreads {
    messages: Arc<dyn MessagingRepository>,
    present: Arc<PresentThreads>,
    total_unread: Arc<GetTotalUnreadCount>,
}

impl ListThreads {
    pub fn new(
        messages: Arc<dyn MessagingRepository>,
        present: Arc<PresentThreads>,
        total_unread: Arc<GetTotalUnreadCount>,
    ) -> ListThreads {
        ListThreads {
            messages,
            present,
            total_unread,
        }
    }

    pub async fn call(
        &self,
        viewer: ProfileId,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<ThreadPage, ListThreadsError> {
        let limit = page_limit(limit);
        let messages = &*self.messages;
        // Threads of a hidden counterpart stay in the list, so nothing is dropped from a fetched page.
        let page = fill(
            limit,
            cursor,
            |after| async move {
                messages
                    .list_threads(viewer, after.as_ref(), limit + 1)
                    .await
            },
            |rows| async move { Ok::<_, PortError>(rows) },
        )
        .await?;
        let threads = self.present.many(viewer, page.items).await?;
        let total_unread_count = self.total_unread.call(viewer).await?;
        Ok(ThreadPage {
            threads,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
            total_unread_count,
        })
    }
}
