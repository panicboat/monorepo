use std::sync::Arc;

use crate::profile::use_cases::ActingProfile;
use crate::review::ports::{ReviewCounts, ReviewRepository, ReviewScope};
use crate::review::use_cases::{AuthorizeGuest, PresentReviews, ReviewView, Viewer};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Page, PortError, page_limit};

#[derive(Debug, thiserror::Error)]
pub enum ListMyReviewsError {
    #[error("{0}")]
    Forbidden(&'static str),
    #[error(transparent)]
    Port(#[from] PortError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyPage {
    pub page: Page<ReviewView>,
    pub counts: ReviewCounts,
}

pub struct ListMyReviews {
    guest: Arc<AuthorizeGuest>,
    reviews: Arc<dyn ReviewRepository>,
    present: Arc<PresentReviews>,
}

impl ListMyReviews {
    pub const NO_COUNTS: ReviewCounts = ReviewCounts {
        total: 0,
        unrated: 0,
    };

    pub fn new(
        guest: Arc<AuthorizeGuest>,
        reviews: Arc<dyn ReviewRepository>,
        present: Arc<PresentReviews>,
    ) -> ListMyReviews {
        ListMyReviews {
            guest,
            reviews,
            present,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<MyPage, ListMyReviewsError> {
        if !self.guest.call(acting.account).await? {
            return Err(ListMyReviewsError::Forbidden(AuthorizeGuest::GUEST_ONLY));
        }
        let limit = page_limit(limit);
        let counts = match cursor {
            None => self.reviews.counts_by_account(acting.account).await?,
            Some(_) => ListMyReviews::NO_COUNTS,
        };
        let reviews = &*self.reviews;
        let scope = ReviewScope::AuthorAccount(acting.account);
        let page = fill(
            limit,
            cursor,
            |after| async move { reviews.list(scope, after.as_ref(), limit + 1).await },
            |rows| async move { Ok::<_, PortError>(rows) },
        )
        .await?;
        let viewer = Viewer {
            account: acting.account,
            profile: None,
        };
        Ok(MyPage {
            page: self.present.page(page, viewer).await?,
            counts,
        })
    }
}
