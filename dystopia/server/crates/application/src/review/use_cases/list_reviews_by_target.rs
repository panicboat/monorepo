use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::use_cases::{ActingProfile, ListVisibleProfileIds};
use crate::review::ports::{RatingSummary, ReviewRepository, ReviewScope};
use crate::review::use_cases::{FilterVisibleReviews, PresentReviews, ReviewView, Viewer};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Page, PortError, page_limit};

const UNKNOWN_PROFILE: &str = "Unknown profile";

#[derive(Debug, thiserror::Error)]
pub enum ListReviewsByTargetError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetPage {
    pub page: Page<ReviewView>,
    pub summary: RatingSummary,
    pub hidden_by_lock: bool,
}

pub struct ListReviewsByTarget {
    reviews: Arc<dyn ReviewRepository>,
    visible: Arc<ListVisibleProfileIds>,
    filter: Arc<FilterVisibleReviews>,
    present: Arc<PresentReviews>,
}

impl ListReviewsByTarget {
    pub const NO_SUMMARY: RatingSummary = RatingSummary {
        average_rating: 0.0,
        rater_count: 0,
        review_count: 0,
    };

    pub fn new(
        reviews: Arc<dyn ReviewRepository>,
        visible: Arc<ListVisibleProfileIds>,
        filter: Arc<FilterVisibleReviews>,
        present: Arc<PresentReviews>,
    ) -> ListReviewsByTarget {
        ListReviewsByTarget {
            reviews,
            visible,
            filter,
            present,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        target_profile_id: &str,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<TargetPage, ListReviewsByTargetError> {
        let target = ProfileId::parse(target_profile_id)
            .ok_or_else(|| ListReviewsByTargetError::Invalid(UNKNOWN_PROFILE.to_string()))?;
        let limit = page_limit(limit);
        if !self.visible.call(&[target]).await?.contains(&target) {
            return Ok(hidden(false));
        }
        if !self.filter.lock_passable(acting.profile, target).await? {
            let blocked = self.filter.blocked(acting.profile, target).await?;
            return Ok(hidden(!blocked));
        }
        let reviews = &*self.reviews;
        let filter = &*self.filter;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                reviews
                    .list(ReviewScope::Target(target), after.as_ref(), limit + 1)
                    .await
            },
            |rows| filter.on_page(acting.profile, target, rows),
        )
        .await?;
        let viewer = Viewer {
            account: acting.account,
            profile: Some(acting.profile),
        };
        Ok(TargetPage {
            page: self.present.page(page, viewer).await?,
            summary: self.reviews.rating_summary(target).await?,
            hidden_by_lock: false,
        })
    }
}

fn hidden(hidden_by_lock: bool) -> TargetPage {
    TargetPage {
        page: Page::empty(),
        summary: ListReviewsByTarget::NO_SUMMARY,
        hidden_by_lock,
    }
}
