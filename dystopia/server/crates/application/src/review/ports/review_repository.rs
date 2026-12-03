use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::values::{EventId, ReviewId, ReviewRejection};

use crate::shared::{Cursor, Listed, PortError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Save,
    Keep,
    Delete,
}

pub type Change<'a> = &'a mut (dyn FnMut(&mut Review) -> Result<Decision, ReviewRejection> + Send);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewKey {
    Review(ReviewId),
    Event(EventId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Updated {
    Saved(Review),
    Kept(Review),
    Deleted(Review),
}

#[derive(Debug)]
pub enum UpdateError {
    NotFound,
    Rejected(ReviewRejection),
    Port(PortError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewScope {
    Target(ProfileId),
    AuthorProfile(ProfileId),
    AuthorAccount(AccountId),
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatingSummary {
    pub average_rating: f64,
    pub rater_count: i32,
    pub review_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviewCounts {
    pub total: i32,
    pub unrated: i32,
}

#[async_trait]
pub trait ReviewRepository: Send + Sync {
    async fn create(&self, review: &Review) -> Result<Review, PortError>;
    async fn find(&self, id: ReviewId) -> Result<Option<Review>, PortError>;
    async fn update(&self, key: ReviewKey, change: Change<'_>) -> Result<Updated, UpdateError>;
    async fn list(
        &self,
        scope: ReviewScope,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Review>>, PortError>;
    async fn rating_summary(&self, target: ProfileId) -> Result<RatingSummary, PortError>;
    async fn counts_by_account(&self, account: AccountId) -> Result<ReviewCounts, PortError>;
}
