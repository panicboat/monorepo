use std::sync::atomic::Ordering;

use application::review::use_cases::{ListRecentReviewsError, ReviewView};
use application::shared::{Cursor, Page};
use chrono::NaiveDate;
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, OPEN_CAST, OTHER_GUEST, VIEWER,
};

const OTHER_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000e1",
    profile: "0190a000-0000-7000-8000-000000000061",
    cast: true,
    locked: false,
};

async fn recent_page(
    fx: &Fixture,
    who: Actor,
    limit: i32,
    cursor: Option<Cursor>,
) -> Result<Page<ReviewView>, ListRecentReviewsError> {
    fx.list_recent_reviews()
        .call(who.acting(), limit, cursor)
        .await
}

async fn recent(fx: &Fixture, who: Actor) -> Vec<ReviewId> {
    ids(&recent_page(fx, who, 20, None).await.unwrap())
}

fn ids(page: &Page<ReviewView>) -> Vec<ReviewId> {
    page.items.iter().map(|view| view.review.id).collect()
}

fn occurred_on(fx: &Fixture, id: ReviewId, day: u32) {
    let mut review = fx.reviews.stored(id).unwrap();
    review.last_occurred_on = NaiveDate::from_ymd_opt(2026, 10, day).unwrap();
    fx.reviews.insert(review);
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn list_recent_future_is_send() {
    let fx = Fixture::new();
    let use_case = fx.list_recent_reviews();

    assert_send(use_case.call(VIEWER.acting(), 20, None));
}

#[tokio::test]
async fn list_recent_orders_by_the_latest_event_and_leaves_out_a_cast_the_viewer_cannot_reach() {
    let fx = Fixture::new();
    fx.add(OTHER_CAST);
    let older = fx.write(1, GUEST, OPEN_CAST, None, 20);
    let newer = fx.write(2, OTHER_GUEST, OPEN_CAST, None, 10);
    occurred_on(&fx, older, 9);
    occurred_on(&fx, newer, 8);
    fx.write(3, GUEST, OTHER_CAST, None, 0);
    fx.block(OTHER_CAST, OPEN_CAST);

    assert_eq!(recent(&fx, OPEN_CAST).await, vec![older, newer]);
}

#[tokio::test]
async fn list_recent_walks_every_review_once_across_pages_whose_dates_tie() {
    let fx = Fixture::new();
    let written: Vec<ReviewId> = (1..=5)
        .map(|number| {
            let id = fx.write(number, GUEST, OPEN_CAST, None, 0);
            occurred_on(&fx, id, if number <= 3 { 5 } else { 6 });
            id
        })
        .collect();

    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let page = recent_page(&fx, OPEN_CAST, 2, cursor).await.unwrap();
        seen.extend(ids(&page));
        if !page.has_more {
            break;
        }
        cursor = page.next_cursor;
    }

    let mut sorted = seen.clone();
    sorted.sort_by_key(|id| id.to_string());
    sorted.dedup();
    let mut expected = written;
    expected.sort_by_key(|id| id.to_string());
    assert_eq!(seen.len(), 5);
    assert_eq!(sorted, expected);
}

#[tokio::test]
async fn list_recent_leaves_out_a_blocked_author_and_keeps_another() {
    let fx = Fixture::new();
    let blocked = fx.write(1, GUEST, OPEN_CAST, None, 0);
    let kept = fx.write(2, OTHER_GUEST, OPEN_CAST, None, 0);
    fx.block(VIEWER, GUEST);

    let shown = recent(&fx, VIEWER).await;

    assert!(shown.contains(&kept));
    assert!(!shown.contains(&blocked));
}

#[tokio::test]
async fn list_recent_leaves_out_a_review_whose_cast_is_disabled() {
    let fx = Fixture::new();
    fx.add(OTHER_CAST);
    let about_disabled = fx.write(1, GUEST, OTHER_CAST, None, 0);
    fx.disable(OTHER_CAST);

    assert!(!recent(&fx, OTHER_GUEST).await.contains(&about_disabled));
}

#[tokio::test]
async fn list_recent_keeps_a_review_whose_author_is_disabled() {
    let fx = Fixture::new();
    let id = fx.write(1, GUEST, OPEN_CAST, None, 0);
    fx.disable(GUEST);

    assert!(recent(&fx, OTHER_GUEST).await.contains(&id));
}

#[tokio::test]
async fn list_recent_fills_the_page_past_dropped_reviews_and_reports_has_more() {
    let fx = Fixture::new();
    let about_open = fx.write(1, GUEST, OPEN_CAST, None, 20);
    fx.write(2, GUEST, LOCKED_CAST, None, 10);
    let older_open = fx.write(3, GUEST, OPEN_CAST, None, 30);
    fx.write(4, GUEST, LOCKED_CAST, None, 40);

    let first = recent_page(&fx, VIEWER, 1, None).await.unwrap();
    let second = recent_page(&fx, VIEWER, 1, first.next_cursor.clone())
        .await
        .unwrap();

    assert_eq!((ids(&first), first.has_more), (vec![about_open], true));
    assert_eq!((ids(&second), second.has_more), (vec![older_open], false));
}

#[tokio::test]
async fn list_recent_presents_for_the_acting_profile() {
    let fx = Fixture::new();
    let id = fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 0);
    fx.follow(VIEWER, LOCKED_GUEST);

    let page = recent_page(&fx, VIEWER, 20, None).await.unwrap();

    assert_eq!(ids(&page), vec![id]);
    assert_eq!(
        page.items[0]
            .author
            .as_ref()
            .map(|author| author.profile_id),
        Some(LOCKED_GUEST.profile_id())
    );
}

#[tokio::test]
async fn list_recent_passes_on_a_port_error() {
    let fx = Fixture::new();
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = recent_page(&fx, VIEWER, 20, None).await;

    assert!(
        matches!(result, Err(ListRecentReviewsError::Port(_))),
        "{result:?}"
    );
}
