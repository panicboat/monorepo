use std::sync::atomic::Ordering;

use application::review::use_cases::{AuthorPage, ListReviewsByAuthorError};
use application::shared::{Cursor, Page};
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, OPEN_CAST, OTHER_GUEST, VIEWER,
};

const BLOCKED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000c1",
    profile: "0190a000-0000-7000-8000-000000000041",
    cast: true,
    locked: false,
};
const DISABLED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000c2",
    profile: "0190a000-0000-7000-8000-000000000042",
    cast: true,
    locked: false,
};
const PURGED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000c3",
    profile: "0190a000-0000-7000-8000-000000000043",
    cast: true,
    locked: false,
};
const OTHER_OPEN_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000c4",
    profile: "0190a000-0000-7000-8000-000000000044",
    cast: true,
    locked: false,
};

async fn by_author_id(
    fx: &Fixture,
    who: Actor,
    author_profile_id: &str,
    limit: i32,
    cursor: Option<Cursor>,
) -> Result<AuthorPage, ListReviewsByAuthorError> {
    fx.list_reviews_by_author()
        .call(who.acting(), author_profile_id, limit, cursor)
        .await
}

async fn by_author(fx: &Fixture, who: Actor, author: Actor) -> AuthorPage {
    by_author_id(fx, who, author.profile, 20, None)
        .await
        .unwrap()
}

fn ids(page: &AuthorPage) -> Vec<ReviewId> {
    page.page.items.iter().map(|view| view.review.id).collect()
}

fn hidden(hidden_by_lock: bool) -> AuthorPage {
    AuthorPage {
        page: Page::empty(),
        hidden_by_lock,
    }
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn list_by_author_future_is_send() {
    let fx = Fixture::new();
    let use_case = fx.list_reviews_by_author();

    assert_send(use_case.call(VIEWER.acting(), GUEST.profile, 20, None));
}

#[tokio::test]
async fn list_by_author_lists_the_reviews_a_guest_profile_wrote() {
    let fx = Fixture::new();
    let mine = fx.write(1, GUEST, OPEN_CAST, None, 0);
    fx.write(2, OTHER_GUEST, OPEN_CAST, None, 0);

    assert_eq!(ids(&by_author(&fx, OPEN_CAST, GUEST).await), vec![mine]);
}

struct GuestPage {
    plain: ReviewId,
    about_locked: ReviewId,
    about_blocked: ReviewId,
    about_disabled: ReviewId,
}

fn guest_page(fx: &Fixture) -> GuestPage {
    for cast in [BLOCKED_CAST, DISABLED_CAST, PURGED_CAST] {
        fx.add(cast);
    }
    let page = GuestPage {
        plain: fx.write(1, GUEST, OPEN_CAST, None, 40),
        about_locked: fx.write(2, GUEST, LOCKED_CAST, None, 30),
        about_blocked: fx.write(3, GUEST, BLOCKED_CAST, None, 20),
        about_disabled: fx.write(4, GUEST, DISABLED_CAST, None, 10),
    };
    fx.block(VIEWER, BLOCKED_CAST);
    fx.disable(DISABLED_CAST);
    page
}

#[tokio::test]
async fn list_by_author_leaves_out_a_locked_cast_until_the_viewer_follows_it() {
    let fx = Fixture::new();
    let reviews = guest_page(&fx);

    assert!(!ids(&by_author(&fx, VIEWER, GUEST).await).contains(&reviews.about_locked));

    fx.follow(VIEWER, LOCKED_CAST);

    assert!(ids(&by_author(&fx, VIEWER, GUEST).await).contains(&reviews.about_locked));
}

#[tokio::test]
async fn list_by_author_leaves_out_a_cast_the_viewer_blocks() {
    let fx = Fixture::new();
    let reviews = guest_page(&fx);

    assert!(!ids(&by_author(&fx, VIEWER, GUEST).await).contains(&reviews.about_blocked));
}

#[tokio::test]
async fn list_by_author_shows_a_review_about_a_disabled_cast() {
    let fx = Fixture::new();
    let reviews = guest_page(&fx);

    assert!(ids(&by_author(&fx, VIEWER, GUEST).await).contains(&reviews.about_disabled));
}

#[tokio::test]
async fn list_by_author_shows_a_review_about_a_purged_cast() {
    let fx = Fixture::new();
    guest_page(&fx);
    let about_purged = fx.write(5, GUEST, PURGED_CAST, None, 0);
    fx.disable(PURGED_CAST);

    assert!(ids(&by_author(&fx, VIEWER, GUEST).await).contains(&about_purged));
}

#[tokio::test]
async fn list_by_author_shows_the_author_every_review() {
    let fx = Fixture::new();
    let reviews = guest_page(&fx);

    assert_eq!(
        ids(&by_author(&fx, GUEST, GUEST).await),
        vec![
            reviews.about_disabled,
            reviews.about_blocked,
            reviews.about_locked,
            reviews.plain
        ]
    );
}

#[tokio::test]
async fn list_by_author_hides_by_lock_only_without_block() {
    let fx = Fixture::new();
    fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 20);
    fx.write(2, LOCKED_GUEST, LOCKED_CAST, None, 10);

    assert_eq!(by_author(&fx, VIEWER, LOCKED_GUEST).await, hidden(true));

    fx.block(LOCKED_GUEST, VIEWER);

    assert_eq!(by_author(&fx, VIEWER, LOCKED_GUEST).await, hidden(false));
}

#[tokio::test]
async fn list_by_author_returns_every_review_to_a_locked_guest_itself() {
    let fx = Fixture::new();
    let about_open = fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 20);
    let about_locked = fx.write(2, LOCKED_GUEST, LOCKED_CAST, None, 10);

    let page = by_author(&fx, LOCKED_GUEST, LOCKED_GUEST).await;

    assert_eq!(ids(&page), vec![about_locked, about_open]);
    assert!(!page.hidden_by_lock);
}

#[tokio::test]
async fn list_by_author_drops_a_locked_cast_without_reporting_a_lock() {
    let fx = Fixture::new();
    let about_open = fx.write(1, GUEST, OPEN_CAST, None, 20);
    fx.write(2, GUEST, LOCKED_CAST, None, 10);

    let page = by_author(&fx, VIEWER, GUEST).await;

    assert_eq!(ids(&page), vec![about_open]);
    assert!(!page.hidden_by_lock);
}

#[tokio::test]
async fn list_by_author_answers_for_an_inactive_author_with_an_empty_page() {
    let fx = Fixture::new();
    fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 0);
    fx.disable(LOCKED_GUEST);

    assert_eq!(by_author(&fx, VIEWER, LOCKED_GUEST).await, hidden(false));
}

#[tokio::test]
async fn list_by_author_fills_the_page_past_dropped_reviews_and_reports_has_more() {
    let fx = Fixture::new();
    fx.add(OTHER_OPEN_CAST);
    let about_open = fx.write(1, GUEST, OPEN_CAST, None, 20);
    fx.write(2, GUEST, LOCKED_CAST, None, 10);
    let older_open = fx.write(3, GUEST, OTHER_OPEN_CAST, None, 30);
    fx.write(4, GUEST, LOCKED_CAST, None, 40);

    let first = by_author_id(&fx, VIEWER, GUEST.profile, 1, None)
        .await
        .unwrap();
    let second = by_author_id(
        &fx,
        VIEWER,
        GUEST.profile,
        1,
        first.page.next_cursor.clone(),
    )
    .await
    .unwrap();

    assert_eq!((ids(&first), first.page.has_more), (vec![about_open], true));
    assert_eq!(
        (ids(&second), second.page.has_more),
        (vec![older_open], false)
    );
}

#[tokio::test]
async fn list_by_author_hides_a_locked_guest_named_in_uppercase() {
    let fx = Fixture::new();
    fx.write(1, LOCKED_GUEST, OPEN_CAST, None, 5);

    let page = by_author_id(&fx, VIEWER, &LOCKED_GUEST.profile.to_uppercase(), 20, None)
        .await
        .unwrap();

    assert_eq!(page, hidden(true));
}

#[tokio::test]
async fn list_by_author_drops_a_locked_cast_from_a_guest_named_in_uppercase() {
    let fx = Fixture::new();
    let about_open = fx.write(1, GUEST, OPEN_CAST, Some(5), 20);
    fx.write(2, GUEST, LOCKED_CAST, Some(3), 10);

    let page = by_author_id(&fx, VIEWER, &GUEST.profile.to_uppercase(), 20, None)
        .await
        .unwrap();

    assert_eq!(ids(&page), vec![about_open]);
}

#[tokio::test]
async fn list_by_author_answers_an_uppercase_id_as_the_lowercase_one() {
    let fx = Fixture::new();
    fx.write(1, GUEST, OPEN_CAST, Some(5), 20);
    fx.write(2, GUEST, LOCKED_CAST, Some(3), 10);
    fx.follow(VIEWER, LOCKED_CAST);

    let upper = by_author_id(&fx, VIEWER, &GUEST.profile.to_uppercase(), 20, None)
        .await
        .unwrap();

    assert_eq!(upper, by_author(&fx, VIEWER, GUEST).await);
    assert_eq!(upper.page.items.len(), 2);
}

#[tokio::test]
async fn list_by_author_rejects_a_malformed_id() {
    let fx = Fixture::new();

    let result = by_author_id(&fx, VIEWER, "not-a-uuid", 20, None).await;

    assert!(
        matches!(&result, Err(ListReviewsByAuthorError::Invalid(message)) if message == "Unknown profile"),
        "{result:?}"
    );
}

#[tokio::test]
async fn list_by_author_passes_on_a_port_error() {
    let fx = Fixture::new();
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = by_author_id(&fx, VIEWER, GUEST.profile, 20, None).await;

    assert!(
        matches!(result, Err(ListReviewsByAuthorError::Port(_))),
        "{result:?}"
    );
}
