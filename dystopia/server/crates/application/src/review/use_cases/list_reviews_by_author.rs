use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::use_cases::{ActingProfile, ListVisibleProfileIds};
use crate::review::ports::{ReviewRepository, ReviewScope};
use crate::review::use_cases::{FilterVisibleReviews, PresentReviews, ReviewView, Viewer};
use crate::shared::visible_page::fill;
use crate::shared::{Cursor, Page, PortError, page_limit};

const UNKNOWN_PROFILE: &str = "Unknown profile";

#[derive(Debug, thiserror::Error)]
pub enum ListReviewsByAuthorError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorPage {
    pub page: Page<ReviewView>,
    pub hidden_by_lock: bool,
}

pub struct ListReviewsByAuthor {
    reviews: Arc<dyn ReviewRepository>,
    visible: Arc<ListVisibleProfileIds>,
    filter: Arc<FilterVisibleReviews>,
    present: Arc<PresentReviews>,
}

impl ListReviewsByAuthor {
    pub fn new(
        reviews: Arc<dyn ReviewRepository>,
        visible: Arc<ListVisibleProfileIds>,
        filter: Arc<FilterVisibleReviews>,
        present: Arc<PresentReviews>,
    ) -> ListReviewsByAuthor {
        ListReviewsByAuthor {
            reviews,
            visible,
            filter,
            present,
        }
    }

    pub async fn call(
        &self,
        acting: ActingProfile,
        author_profile_id: &str,
        limit: i32,
        cursor: Option<Cursor>,
    ) -> Result<AuthorPage, ListReviewsByAuthorError> {
        let author = ProfileId::parse(author_profile_id)
            .ok_or_else(|| ListReviewsByAuthorError::Invalid(UNKNOWN_PROFILE.to_string()))?;
        let limit = page_limit(limit);
        if !self.visible.call(&[author]).await?.contains(&author) {
            return Ok(hidden(false));
        }
        if !self.filter.lock_passable(acting.profile, author).await? {
            let blocked = self.filter.blocked(acting.profile, author).await?;
            return Ok(hidden(!blocked));
        }
        let reviews = &*self.reviews;
        let filter = &*self.filter;
        let page = fill(
            limit,
            cursor,
            |after| async move {
                reviews
                    .list(
                        ReviewScope::AuthorProfile(author),
                        after.as_ref(),
                        limit + 1,
                    )
                    .await
            },
            |rows| filter.on_page(acting.profile, author, rows),
        )
        .await?;
        let viewer = Viewer {
            account: acting.account,
            profile: Some(acting.profile),
        };
        Ok(AuthorPage {
            page: self.present.page(page, viewer).await?,
            hidden_by_lock: false,
        })
    }
}

fn hidden(hidden_by_lock: bool) -> AuthorPage {
    AuthorPage {
        page: Page::empty(),
        hidden_by_lock,
    }
}
