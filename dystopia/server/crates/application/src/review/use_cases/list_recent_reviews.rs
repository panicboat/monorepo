use std::sync::Arc;

use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{ReviewRepository, ReviewScope};
use crate::review::use_cases::{FilterVisibleReviews, PresentReviews, ReviewView, Viewer};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Page, PortError, page_limit};

#[derive(Debug, thiserror::Error)]
pub enum ListRecentReviewsError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct ListRecentReviews {
    reviews: Arc<dyn ReviewRepository>,
    filter: Arc<FilterVisibleReviews>,
    present: Arc<PresentReviews>,
}

impl ListRecentReviews {
    pub fn new(
        reviews: Arc<dyn ReviewRepository>,
        filter: Arc<FilterVisibleReviews>,
        present: Arc<PresentReviews>,
    ) -> ListRecentReviews {
        ListRecentReviews {
            reviews,
            filter,
            present,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<Page<ReviewView>, ListRecentReviewsError> {
        let limit = page_limit(limit);
        let reviews = &*self.reviews;
        let filter = &*self.filter;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                reviews
                    .list(ReviewScope::Recent, after.as_ref(), limit + 1)
                    .await
            },
            |rows| filter.recent(acting.profile, rows),
        )
        .await?;
        let viewer = Viewer {
            account: acting.account,
            profile: Some(acting.profile),
        };
        Ok(self.present.page(page, viewer).await?)
    }
}
