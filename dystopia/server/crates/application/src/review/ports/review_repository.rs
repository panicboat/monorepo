use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::values::{EventId, ReviewId, ReviewRejection};

use crate::shared::{Cursor, Listed, PortError};

pub const REVIEW_NOT_FOUND: &str = "Review not found";
pub const EVENT_NOT_FOUND: &str = "Event not found";
const NOT_THE_AUTHOR: &str = "Not the author";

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

impl ReviewKey {
    pub fn not_found(&self) -> &'static str {
        match self {
            ReviewKey::Review(_) => REVIEW_NOT_FOUND,
            ReviewKey::Event(_) => EVENT_NOT_FOUND,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Updated {
    Saved(Review),
    Kept(Review),
    Deleted(Review),
}

impl Updated {
    pub fn into_stored(self) -> Option<Review> {
        match self {
            Updated::Saved(review) | Updated::Kept(review) => Some(review),
            Updated::Deleted(_) => None,
        }
    }
}

#[derive(Debug)]
pub enum UpdateError {
    NotFound,
    Rejected(ReviewRejection),
    Port(PortError),
}

impl UpdateError {
    pub fn into_failure(self, key: ReviewKey) -> WriteFailure {
        match self {
            UpdateError::NotFound => WriteFailure::Invalid(key.not_found().to_string()),
            UpdateError::Rejected(rejection) => rejection.into(),
            UpdateError::Port(error) => WriteFailure::Port(error),
        }
    }
}

#[derive(Debug)]
pub enum WriteFailure {
    Forbidden(&'static str),
    Invalid(String),
    Port(PortError),
}

impl From<ReviewRejection> for WriteFailure {
    fn from(rejection: ReviewRejection) -> WriteFailure {
        match rejection {
            ReviewRejection::NotAuthor => WriteFailure::Forbidden(NOT_THE_AUTHOR),
            other => WriteFailure::Invalid(other.to_string()),
        }
    }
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
