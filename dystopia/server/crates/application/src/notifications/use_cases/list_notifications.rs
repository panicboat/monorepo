use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::notifications::ports::{Notification, NotificationRepository};
use crate::notifications::use_cases::{GetUnreadCount, GetUnreadCountError};
use crate::profile::use_cases::{ListVisibleProfileIds, ProfileSummary, SummarizeProfiles};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Listed, PortError, page_limit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationView {
    pub notification: Notification,
    pub actor: Option<ProfileSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationPage {
    pub items: Vec<NotificationView>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
    pub unread_count: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum ListNotificationsError {
    #[error(transparent)]
    Port(#[from] PortError),
}

impl From<GetUnreadCountError> for ListNotificationsError {
    fn from(error: GetUnreadCountError) -> ListNotificationsError {
        match error {
            GetUnreadCountError::Port(error) => ListNotificationsError::Port(error),
        }
    }
}

pub struct ListNotifications {
    notifications: Arc<dyn NotificationRepository>,
    visible: Arc<ListVisibleProfileIds>,
    summarize: Arc<SummarizeProfiles>,
    unread: Arc<GetUnreadCount>,
}

impl ListNotifications {
    pub fn new(
        notifications: Arc<dyn NotificationRepository>,
        visible: Arc<ListVisibleProfileIds>,
        summarize: Arc<SummarizeProfiles>,
        unread: Arc<GetUnreadCount>,
    ) -> ListNotifications {
        ListNotifications {
            notifications,
            visible,
            summarize,
            unread,
        }
    }

    pub async fn call(
        &self,
        recipient: ProfileId,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<NotificationPage, ListNotificationsError> {
        let limit = page_limit(limit);
        let notifications = &*self.notifications;
        let visible = &*self.visible;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                notifications
                    .list(recipient, after.as_ref(), limit + 1)
                    .await
            },
            |rows| keep_visible_actors(visible, rows),
        )
        .await?;
        let summaries = self.summarize.call(&actors_of(&page.items)).await?;
        let unread_count = self.unread.call(recipient).await?;
        let items = page
            .items
            .into_iter()
            .map(|notification| NotificationView {
                actor: summaries.get(&notification.latest_actor).cloned(),
                notification,
            })
            .collect();
        Ok(NotificationPage {
            items,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
            unread_count,
        })
    }
}

async fn keep_visible_actors(
    visible: &ListVisibleProfileIds,
    rows: Vec<Listed<Notification>>,
) -> Result<Vec<Listed<Notification>>, PortError> {
    let shown = visible
        .call(&actors_of(rows.iter().map(|row| &row.item)))
        .await?;
    Ok(rows
        .into_iter()
        .filter(|row| shown.contains(&row.item.latest_actor))
        .collect())
}

fn actors_of<'a>(notifications: impl IntoIterator<Item = &'a Notification>) -> Vec<ProfileId> {
    let mut actors = Vec::new();
    for notification in notifications {
        if !actors.contains(&notification.latest_actor) {
            actors.push(notification.latest_actor);
        }
    }
    actors
}
