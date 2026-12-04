mod attachment;
mod disclosure;
mod visibility;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::values::ReviewId;

const AUTHOR_ACCOUNT: &str = "0190a000-0000-7000-8000-000000000001";
const VIEWER_ACCOUNT: &str = "0190a000-0000-7000-8000-000000000009";
const GUEST: &str = "0190a000-0000-7000-8000-000000000002";
const OTHER_GUEST: &str = "0190a000-0000-7000-8000-000000000004";
const CAST: &str = "0190a000-0000-7000-8000-000000000003";
const VIEWER: &str = "0190a000-0000-7000-8000-000000000005";
const REVIEW: &str = "0190a000-0000-7000-8000-0000000000c1";

fn account(value: &str) -> AccountId {
    AccountId::parse(value).unwrap()
}

fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

fn review() -> Review {
    let at = DateTime::<Utc>::UNIX_EPOCH + Duration::days(20_000);
    Review {
        id: ReviewId::parse(REVIEW).unwrap(),
        author_account: account(AUTHOR_ACCOUNT),
        author_profile: profile(GUEST),
        target_profile: profile(CAST),
        rating: None,
        last_occurred_on: NaiveDate::from_ymd_opt(2026, 10, 10).unwrap(),
        last_activity_at: at,
        created_at: at,
        updated_at: at,
        events: Vec::new(),
    }
}
