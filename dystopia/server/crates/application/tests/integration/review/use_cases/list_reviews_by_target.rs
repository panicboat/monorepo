use std::sync::atomic::Ordering;

use application::review::ports::RatingSummary;
use application::review::use_cases::{ListReviewsByTarget, ListReviewsByTargetError, TargetPage};
use application::shared::{Cursor, Page};
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, OPEN_CAST, OTHER_GUEST, VIEWER,
};

const THIRD_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b1",
    profile: "0190a000-0000-7000-8000-000000000031",
    cast: false,
    locked: false,
};

async fn by_target_id(
    fx: &Fixture,
    who: Actor,
    target_profile_id: &str,
    limit: i32,
    cursor: Option<Cursor>,
) -> Result<TargetPage, ListReviewsByTargetError> {
    fx.list_reviews_by_target()
        .call(who.acting(), target_profile_id, limit, cursor)
        .await
}

async fn by_target(fx: &Fixture, who: Actor, cast: Actor) -> TargetPage {
    by_target_id(fx, who, cast.profile, 20, None).await.unwrap()
}

fn ids(page: &TargetPage) -> Vec<ReviewId> {
    page.page.items.iter().map(|view| view.review.id).collect()
}

fn summary(average_rating: f64, rater_count: i32, review_count: i32) -> RatingSummary {
    RatingSummary {
        average_rating,
        rater_count,
        review_count,
    }
}

fn hidden(hidden_by_lock: bool) -> TargetPage {
    TargetPage {
        page: Page::empty(),
        summary: ListReviewsByTarget::NO_SUMMARY,
        hidden_by_lock,
    }
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn list_by_target_future_is_send() {
    let fx = Fixture::new();
    let use_case = fx.list_reviews_by_target();

    assert_send(use_case.call(VIEWER.acting(), OPEN_CAST.profile, 20, None));
}

#[tokio::test]
async fn list_by_target_lists_unrated_reviews_with_the_summary_of_the_rated_ones() {
    let fx = Fixture::new();
    let first = fx.write(1, GUEST, OPEN_CAST, Some(5), 30);
    let second = fx.write(2, OTHER_GUEST, OPEN_CAST, Some(3), 20);
    let unrated = fx.write(3, GUEST, OPEN_CAST, None, 10);

    let page = by_target(&fx, OPEN_CAST, OPEN_CAST).await;

    assert_eq!(ids(&page), vec![unrated, second, first]);
    assert_eq!(page.summary, summary(4.0, 2, 2));
}

#[tokio::test]
async fn list_by_target_pages_with_a_cursor() {
    let fx = Fixture::new();
    let older = fx.write(1, GUEST, OPEN_CAST, None, 20);
    let newer = fx.write(2, GUEST, OPEN_CAST, None, 10);

    let first = by_target_id(&fx, OPEN_CAST, OPEN_CAST.profile, 1, None)
        .await
        .unwrap();
    let rest = by_target_id(
        &fx,
        OPEN_CAST,
        OPEN_CAST.profile,
        1,
        first.page.next_cursor.clone(),
    )
    .await
    .unwrap();

    assert_eq!((ids(&first), first.page.has_more), (vec![newer], true));
    assert_eq!((ids(&rest), rest.page.has_more), (vec![older], false));
    assert_eq!(rest.page.next_cursor, None);
}

#[tokio::test]
async fn list_by_target_hides_a_blocked_author_but_keeps_the_summary() {
    let fx = Fixture::new();
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.block(VIEWER, GUEST);

    let page = by_target(&fx, VIEWER, OPEN_CAST).await;

    assert!(page.page.items.is_empty());
    assert_eq!(page.summary, summary(4.0, 1, 1));
}

#[tokio::test]
async fn list_by_target_fills_the_page_past_blocked_authors_and_reports_no_more() {
    let fx = Fixture::new();
    let shown = fx.write(1, GUEST, OPEN_CAST, None, 60);
    fx.write(2, LOCKED_GUEST, OPEN_CAST, None, 3600);
    fx.write(3, OTHER_GUEST, OPEN_CAST, None, 7200);
    fx.block(VIEWER, LOCKED_GUEST);
    fx.block(VIEWER, OTHER_GUEST);

    let page = by_target_id(&fx, VIEWER, OPEN_CAST.profile, 1, None)
        .await
        .unwrap();

    assert_eq!((ids(&page), page.page.has_more), (vec![shown], false));
    assert_eq!(page.page.next_cursor, None);
}

#[tokio::test]
async fn list_by_target_answers_for_an_inactive_cast_as_for_a_missing_profile() {
    let fx = Fixture::new();
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.disable(OPEN_CAST);

    assert_eq!(by_target(&fx, OTHER_GUEST, OPEN_CAST).await, hidden(false));
}

#[tokio::test]
async fn list_by_target_keeps_reviews_and_summary_after_the_authors_go_inactive() {
    let fx = Fixture::new();
    fx.add(THIRD_GUEST);
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.write(2, OTHER_GUEST, OPEN_CAST, Some(2), 0);
    fx.write(3, THIRD_GUEST, OPEN_CAST, Some(3), 0);
    fx.disable(GUEST);
    fx.disable(OTHER_GUEST);
    fx.disable(THIRD_GUEST);

    let page = by_target(&fx, VIEWER, OPEN_CAST).await;

    assert_eq!(page.page.items.len(), 3);
    assert_eq!(page.summary, summary(3.0, 3, 3));
}

#[tokio::test]
async fn list_by_target_hides_an_inactive_authors_review_from_a_viewer_the_author_blocked() {
    let fx = Fixture::new();
    fx.write(1, GUEST, OPEN_CAST, Some(4), 0);
    fx.disable(GUEST);
    fx.block(GUEST, VIEWER);

    assert!(
        by_target(&fx, VIEWER, OPEN_CAST)
            .await
            .page
            .items
            .is_empty()
    );
}

#[tokio::test]
async fn list_by_target_hides_by_lock_only_without_block() {
    let fx = Fixture::new();
    fx.write(1, GUEST, LOCKED_CAST, Some(5), 20);
    fx.write(2, LOCKED_GUEST, LOCKED_CAST, Some(3), 10);

    assert_eq!(by_target(&fx, VIEWER, LOCKED_CAST).await, hidden(true));

    fx.block(LOCKED_CAST, VIEWER);

    assert_eq!(by_target(&fx, VIEWER, LOCKED_CAST).await, hidden(false));
}

#[tokio::test]
async fn list_by_target_hides_a_locked_cast_from_a_pending_follower() {
    let fx = Fixture::new();
    fx.write(1, GUEST, LOCKED_CAST, Some(5), 20);
    fx.request_follow(VIEWER, LOCKED_CAST);

    assert_eq!(by_target(&fx, VIEWER, LOCKED_CAST).await, hidden(true));
}

#[tokio::test]
async fn list_by_target_shows_a_locked_cast_to_a_follower_and_to_the_cast() {
    let fx = Fixture::new();
    let from_guest = fx.write(1, GUEST, LOCKED_CAST, Some(5), 20);
    let from_locked_guest = fx.write(2, LOCKED_GUEST, LOCKED_CAST, Some(3), 10);
    fx.follow(VIEWER, LOCKED_CAST);

    for who in [VIEWER, LOCKED_CAST] {
        let page = by_target(&fx, who, LOCKED_CAST).await;

        assert_eq!(ids(&page), vec![from_locked_guest, from_guest]);
        assert_eq!(page.summary, summary(4.0, 2, 2));
        assert!(!page.hidden_by_lock);
    }
}

#[tokio::test]
async fn list_by_target_keeps_the_summary_of_an_unlocked_cast_for_every_viewer() {
    let fx = Fixture::new();
    let from_guest = fx.write(1, GUEST, OPEN_CAST, Some(5), 20);
    let from_locked_guest = fx.write(2, LOCKED_GUEST, OPEN_CAST, Some(3), 10);

    for who in [VIEWER, OPEN_CAST, GUEST] {
        let page = by_target(&fx, who, OPEN_CAST).await;

        assert_eq!(page.summary, summary(4.0, 2, 2));
        assert!(!page.hidden_by_lock);
    }
    assert_eq!(
        ids(&by_target(&fx, VIEWER, OPEN_CAST).await),
        vec![from_locked_guest, from_guest]
    );
}

#[tokio::test]
async fn list_by_target_gives_a_viewer_blocked_by_an_unlocked_cast_the_summary_without_reviews() {
    let fx = Fixture::new();
    fx.write(1, GUEST, OPEN_CAST, Some(5), 20);
    fx.write(2, OTHER_GUEST, OPEN_CAST, Some(3), 10);
    fx.block(OPEN_CAST, VIEWER);

    let page = by_target(&fx, VIEWER, OPEN_CAST).await;

    assert!(page.page.items.is_empty());
    assert_eq!(page.summary, summary(4.0, 2, 2));
    assert!(!page.hidden_by_lock);
}

#[tokio::test]
async fn list_by_target_hides_a_locked_cast_named_in_uppercase() {
    let fx = Fixture::new();
    fx.write(1, GUEST, LOCKED_CAST, Some(3), 10);
    let upper = LOCKED_CAST.profile.to_uppercase();

    let page = by_target_id(&fx, VIEWER, &upper, 20, None).await.unwrap();
    assert_eq!(page, hidden(true));

    fx.block(LOCKED_CAST, VIEWER);

    let page = by_target_id(&fx, VIEWER, &upper, 20, None).await.unwrap();
    assert_eq!(page, hidden(false));
}

#[tokio::test]
async fn list_by_target_answers_an_uppercase_id_as_the_lowercase_one() {
    let fx = Fixture::new();
    let about_open = fx.write(1, GUEST, OPEN_CAST, Some(5), 20);
    fx.write(2, GUEST, LOCKED_CAST, Some(3), 10);
    let from_locked_guest = fx.write(3, LOCKED_GUEST, OPEN_CAST, None, 5);
    fx.follow(VIEWER, LOCKED_CAST);

    let upper = by_target_id(&fx, VIEWER, &OPEN_CAST.profile.to_uppercase(), 20, None)
        .await
        .unwrap();

    assert_eq!(upper, by_target(&fx, VIEWER, OPEN_CAST).await);
    assert_eq!(ids(&upper), vec![from_locked_guest, about_open]);
}

#[tokio::test]
async fn list_by_target_rejects_a_malformed_id() {
    let fx = Fixture::new();

    let result = by_target_id(&fx, VIEWER, "not-a-uuid", 20, None).await;

    assert!(
        matches!(&result, Err(ListReviewsByTargetError::Invalid(message)) if message == "Unknown profile"),
        "{result:?}"
    );
}

#[tokio::test]
async fn list_by_target_passes_on_a_port_error() {
    let fx = Fixture::new();
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = by_target_id(&fx, VIEWER, OPEN_CAST.profile, 20, None).await;

    assert!(
        matches!(result, Err(ListReviewsByTargetError::Port(_))),
        "{result:?}"
    );
}
