use std::sync::atomic::Ordering;

use application::review::ports::ReviewCounts;
use application::review::use_cases::{ListMyReviewsError, MyPage};
use application::shared::Cursor;
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, OTHER_GUEST, VIEWER,
};

const DISABLED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d1",
    profile: "0190a000-0000-7000-8000-000000000051",
    cast: true,
    locked: false,
};
const DEACTIVATED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000d2",
    profile: "0190a000-0000-7000-8000-000000000052",
    cast: true,
    locked: false,
};

async fn mine(
    fx: &Fixture,
    who: Actor,
    limit: i32,
    cursor: Option<Cursor>,
) -> Result<MyPage, ListMyReviewsError> {
    fx.list_my_reviews().call(who.acting(), limit, cursor).await
}

fn ids(page: &MyPage) -> Vec<ReviewId> {
    page.page.items.iter().map(|view| view.review.id).collect()
}

fn counts(total: i32, unrated: i32) -> ReviewCounts {
    ReviewCounts { total, unrated }
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn list_my_reviews_future_is_send() {
    let fx = Fixture::new();
    let use_case = fx.list_my_reviews();

    assert_send(use_case.call(GUEST.acting(), 20, None));
}

#[tokio::test]
async fn list_my_reviews_lists_and_counts_a_review_about_a_disabled_cast() {
    let fx = Fixture::new();
    fx.add(DISABLED_CAST);
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.write(2, GUEST, DISABLED_CAST, None, 0);
    fx.disable(DISABLED_CAST);

    let page = mine(&fx, GUEST, 20, None).await.unwrap();

    assert_eq!(page.page.items.len(), 2);
    assert_eq!(page.counts, counts(2, 1));
}

#[tokio::test]
async fn list_my_reviews_counts_reviews_about_casts_no_longer_visible() {
    let fx = Fixture::new();
    fx.add(DISABLED_CAST);
    fx.add(DEACTIVATED_CAST);
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.write(2, GUEST, OPEN_CAST, None, 10);
    fx.write(3, GUEST, DISABLED_CAST, Some(3), 0);
    fx.write(4, GUEST, DISABLED_CAST, None, 0);
    fx.write(5, GUEST, DEACTIVATED_CAST, Some(3), 0);
    fx.write(6, GUEST, DEACTIVATED_CAST, None, 0);
    fx.disable(DISABLED_CAST);
    fx.disable(DEACTIVATED_CAST);

    let page = mine(&fx, GUEST, 20, None).await.unwrap();

    assert_eq!(page.counts, counts(6, 3));
}

#[tokio::test]
async fn list_my_reviews_counts_only_on_first_page() {
    let fx = Fixture::new();
    let older = fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 20);
    let newer = fx.write(2, LOCKED_GUEST_ALT, OPEN_CAST, Some(3), 10);
    fx.write(3, OTHER_GUEST, OPEN_CAST, None, 0);

    let first = mine(&fx, LOCKED_GUEST, 1, None).await.unwrap();
    let rest = mine(&fx, LOCKED_GUEST, 1, first.page.next_cursor.clone())
        .await
        .unwrap();

    assert_eq!((ids(&first), first.page.has_more), (vec![newer], true));
    assert_eq!(first.counts, counts(2, 1));
    assert_eq!((ids(&rest), rest.page.has_more), (vec![older], false));
    assert_eq!(rest.counts, counts(0, 0));
}

#[tokio::test]
async fn list_my_reviews_shows_the_author_on_every_profile_of_the_account() {
    let fx = Fixture::new();
    fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 0);

    let page = mine(&fx, LOCKED_GUEST_ALT, 20, None).await.unwrap();

    let view = &page.page.items[0];
    assert_eq!(
        view.author.as_ref().map(|author| author.profile_id),
        Some(LOCKED_GUEST.profile_id())
    );
    assert!(view.is_mine);
}

#[tokio::test]
async fn list_my_reviews_refuses_an_account_that_is_not_a_guest() {
    let fx = Fixture::new();

    let result = mine(&fx, OPEN_CAST, 20, None).await;

    assert!(
        matches!(result, Err(ListMyReviewsError::Forbidden("Guest only"))),
        "{result:?}"
    );
}

#[tokio::test]
async fn list_my_reviews_passes_on_a_port_error() {
    let fx = Fixture::new();
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = mine(&fx, VIEWER, 20, None).await;

    assert!(
        matches!(result, Err(ListMyReviewsError::Port(_))),
        "{result:?}"
    );
}
