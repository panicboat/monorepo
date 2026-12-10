use std::sync::Arc;

use chrono::{DateTime, Utc};
use domain::footprints::policies::unread;
use domain::profile::values::ProfileId;

use crate::footprints::ports::{FootprintsRepository, Visit};
use crate::profile::use_cases::{ListVisibleProfileIds, ProfileSummary, SummarizeProfiles};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Listed, PortError, page_limit};
use crate::social::use_cases::ListBlockedProfileIds;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootprintView {
    pub visitor: ProfileSummary,
    pub last_visited_at: DateTime<Utc>,
    pub visit_count: i32,
    pub is_unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootprintPage {
    pub footprints: Vec<FootprintView>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ListFootprintsError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct ListFootprints {
    footprints: Arc<dyn FootprintsRepository>,
    blocked: Arc<ListBlockedProfileIds>,
    visible: Arc<ListVisibleProfileIds>,
    summarize: Arc<SummarizeProfiles>,
}

impl ListFootprints {
    pub fn new(
        footprints: Arc<dyn FootprintsRepository>,
        blocked: Arc<ListBlockedProfileIds>,
        visible: Arc<ListVisibleProfileIds>,
        summarize: Arc<SummarizeProfiles>,
    ) -> ListFootprints {
        ListFootprints {
            footprints,
            blocked,
            visible,
            summarize,
        }
    }

    pub async fn call(
        &self,
        viewer: ProfileId,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<FootprintPage, ListFootprintsError> {
        let limit = page_limit(limit);
        let excluded: Vec<ProfileId> = self.blocked.call(viewer).await?.into_iter().collect();
        let footprints = &*self.footprints;
        let visible = &*self.visible;
        let excluded = &excluded;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                footprints
                    .list_for_visited(viewer, after.as_ref(), limit + 1, excluded)
                    .await
            },
            |rows| keep_visible_visitors(visible, rows),
        )
        .await?;
        let visitors: Vec<ProfileId> = page.items.iter().map(|visit| visit.visitor).collect();
        let summaries = self.summarize.call(&visitors).await?;
        let last_read = self.footprints.last_read_at(viewer).await?;
        let footprints = page
            .items
            .into_iter()
            // SILENT: a visitor hidden after the visibility check has no summary, so the row is left out rather than sent without a visitor.
            .filter_map(|visit| {
                let visitor = summaries.get(&visit.visitor)?.clone();
                Some(FootprintView {
                    visitor,
                    last_visited_at: visit.last_visited_at,
                    visit_count: visit.visit_count,
                    is_unread: unread::is_unread(visit.last_visited_at, last_read),
                })
            })
            .collect();
        Ok(FootprintPage {
            footprints,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
        })
    }
}

async fn keep_visible_visitors(
    visible: &ListVisibleProfileIds,
    rows: Vec<Listed<Visit>>,
) -> Result<Vec<Listed<Visit>>, PortError> {
    let visitors: Vec<ProfileId> = rows.iter().map(|row| row.item.visitor).collect();
    let shown = visible.call(&visitors).await?;
    Ok(rows
        .into_iter()
        .filter(|row| shown.contains(&row.item.visitor))
        .collect())
}
