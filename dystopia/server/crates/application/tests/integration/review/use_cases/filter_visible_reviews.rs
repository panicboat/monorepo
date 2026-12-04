use std::sync::atomic::Ordering;

use application::shared::Listed;
use domain::review::entities::Review;
use domain::review::values::ReviewId;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, OPEN_CAST, VIEWER, listed, review, review_id,
};

fn ids(rows: &[Listed<Review>]) -> Vec<ReviewId> {
    rows.iter().map(|row| row.item.id).collect()
}

async fn on_page(fx: &Fixture, viewer: Actor, owner: Actor, reviews: &[Review]) -> Vec<ReviewId> {
    let rows = reviews.iter().cloned().map(listed).collect();
    let kept = fx
        .filter_visible_reviews()
        .on_page(viewer.profile_id(), owner.profile_id(), rows)
        .await
        .unwrap();
    ids(&kept)
}

async fn recent(fx: &Fixture, viewer: Actor, reviews: &[Review]) -> Vec<ReviewId> {
    let rows = reviews.iter().cloned().map(listed).collect();
    let kept = fx
        .filter_visible_reviews()
        .recent(viewer.profile_id(), rows)
        .await
        .unwrap();
    ids(&kept)
}

async fn readable(fx: &Fixture, viewer: Actor, review: &Review) -> bool {
    fx.filter_visible_reviews()
        .readable(viewer.profile_id(), review)
        .await
        .unwrap()
}

async fn owner_shown(fx: &Fixture, viewer: Actor, owner: Actor) -> bool {
    fx.filter_visible_reviews()
        .owner_shown(viewer.profile_id(), owner.profile_id())
        .await
        .unwrap()
}

async fn lock_passable(fx: &Fixture, viewer: Actor, owner: Actor) -> bool {
    fx.filter_visible_reviews()
        .lock_passable(viewer.profile_id(), owner.profile_id())
        .await
        .unwrap()
}

fn fail_every_lookup(fx: &Fixture) {
    fx.profiles.erroring.store(true, Ordering::SeqCst);
    fx.blocks.erroring.store(true, Ordering::SeqCst);
    fx.follows.erroring.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn on_page_returns_every_review_to_the_owner_without_lookups() {
    let fx = Fixture::new();
    let reviews = [
        review(1, GUEST, LOCKED_CAST),
        review(2, LOCKED_GUEST, LOCKED_CAST),
    ];
    fail_every_lookup(&fx);

    let rows: Vec<Listed<Review>> = reviews.iter().cloned().map(listed).collect();
    let kept = fx
        .filter_visible_reviews()
        .on_page(
            LOCKED_CAST.profile_id(),
            LOCKED_CAST.profile_id(),
            rows.clone(),
        )
        .await
        .unwrap();

    assert_eq!(kept, rows);
}

#[tokio::test]
async fn on_page_returns_nothing_for_no_reviews_without_lookups() {
    let fx = Fixture::new();
    fail_every_lookup(&fx);

    let kept = on_page(&fx, VIEWER, LOCKED_CAST, &[]).await;

    assert!(kept.is_empty());
}

#[tokio::test]
async fn on_page_hides_a_locked_owner_from_a_viewer_who_cannot_pass() {
    let fx = Fixture::new();
    let reviews = [
        review(1, GUEST, LOCKED_CAST),
        review(2, LOCKED_GUEST, LOCKED_CAST),
    ];

    assert!(on_page(&fx, VIEWER, LOCKED_CAST, &reviews).await.is_empty());
}

#[tokio::test]
async fn on_page_hides_a_locked_owner_from_a_pending_follower() {
    let fx = Fixture::new();
    fx.request_follow(VIEWER, LOCKED_CAST);
    let reviews = [
        review(1, GUEST, LOCKED_CAST),
        review(2, LOCKED_GUEST, LOCKED_CAST),
    ];

    assert!(on_page(&fx, VIEWER, LOCKED_CAST, &reviews).await.is_empty());
}

#[tokio::test]
async fn on_page_shows_a_locked_owner_to_a_follower_with_the_reviews_of_a_locked_guest() {
    let fx = Fixture::new();
    fx.follow(VIEWER, LOCKED_CAST);
    let reviews = [
        review(1, LOCKED_GUEST, LOCKED_CAST),
        review(2, GUEST, LOCKED_CAST),
    ];

    assert_eq!(
        on_page(&fx, VIEWER, LOCKED_CAST, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn on_page_keeps_every_review_of_an_unlocked_owner() {
    let fx = Fixture::new();
    let reviews = [
        review(1, LOCKED_GUEST, OPEN_CAST),
        review(2, GUEST, OPEN_CAST),
    ];

    assert_eq!(
        on_page(&fx, VIEWER, OPEN_CAST, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn on_page_hides_an_owner_who_blocks_the_viewer() {
    let fx = Fixture::new();
    fx.block(OPEN_CAST, VIEWER);
    let reviews = [review(1, GUEST, OPEN_CAST)];

    assert!(on_page(&fx, VIEWER, OPEN_CAST, &reviews).await.is_empty());
}

#[tokio::test]
async fn on_page_hides_an_inactive_owner() {
    let fx = Fixture::new();
    fx.disable(OPEN_CAST);
    let reviews = [review(1, GUEST, OPEN_CAST)];

    assert!(on_page(&fx, VIEWER, OPEN_CAST, &reviews).await.is_empty());
}

#[tokio::test]
async fn on_page_drops_the_reviews_of_an_author_the_viewer_blocks() {
    let fx = Fixture::new();
    fx.block(VIEWER, GUEST);
    let reviews = [
        review(1, GUEST, OPEN_CAST),
        review(2, LOCKED_GUEST, OPEN_CAST),
    ];

    assert_eq!(
        on_page(&fx, VIEWER, OPEN_CAST, &reviews).await,
        vec![review_id(2)]
    );
}

#[tokio::test]
async fn on_page_drops_the_review_of_an_inactive_author_who_blocks_the_viewer() {
    let fx = Fixture::new();
    fx.disable(GUEST);
    fx.block(GUEST, VIEWER);
    let reviews = [review(1, GUEST, OPEN_CAST)];

    assert!(on_page(&fx, VIEWER, OPEN_CAST, &reviews).await.is_empty());
}

#[tokio::test]
async fn on_page_drops_a_written_review_about_a_locked_cast_the_viewer_does_not_follow() {
    let fx = Fixture::new();
    let reviews = [review(1, GUEST, LOCKED_CAST), review(2, GUEST, OPEN_CAST)];

    assert_eq!(
        on_page(&fx, VIEWER, GUEST, &reviews).await,
        vec![review_id(2)]
    );
}

#[tokio::test]
async fn on_page_keeps_a_written_review_about_a_locked_cast_for_a_follower_of_the_cast() {
    let fx = Fixture::new();
    fx.follow(VIEWER, LOCKED_CAST);
    let reviews = [review(1, GUEST, LOCKED_CAST), review(2, GUEST, OPEN_CAST)];

    assert_eq!(
        on_page(&fx, VIEWER, GUEST, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn on_page_keeps_a_written_review_about_an_inactive_cast() {
    let fx = Fixture::new();
    fx.disable(LOCKED_CAST);
    let reviews = [review(1, GUEST, LOCKED_CAST), review(2, GUEST, OPEN_CAST)];

    assert_eq!(
        on_page(&fx, VIEWER, GUEST, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn on_page_drops_a_written_review_about_a_cast_the_viewer_blocks() {
    let fx = Fixture::new();
    fx.block(VIEWER, OPEN_CAST);
    fx.disable(LOCKED_CAST);
    let reviews = [review(1, GUEST, OPEN_CAST), review(2, GUEST, LOCKED_CAST)];

    assert_eq!(
        on_page(&fx, VIEWER, GUEST, &reviews).await,
        vec![review_id(2)]
    );
}

#[tokio::test]
async fn on_page_keeps_a_written_review_about_a_locked_viewer() {
    let fx = Fixture::new();
    let reviews = [review(1, GUEST, LOCKED_CAST)];

    assert_eq!(
        on_page(&fx, LOCKED_CAST, GUEST, &reviews).await,
        vec![review_id(1)]
    );
}

#[tokio::test]
async fn on_page_hides_the_written_reviews_of_a_locked_guest_from_a_viewer_who_cannot_pass() {
    let fx = Fixture::new();
    let reviews = [review(1, LOCKED_GUEST, OPEN_CAST)];

    assert!(
        on_page(&fx, VIEWER, LOCKED_GUEST, &reviews)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn on_page_fails_with_port_when_a_lookup_fails() {
    let fx = Fixture::new();
    fx.blocks.erroring.store(true, Ordering::SeqCst);
    let rows = vec![listed(review(1, GUEST, OPEN_CAST))];

    let error = fx
        .filter_visible_reviews()
        .on_page(VIEWER.profile_id(), OPEN_CAST.profile_id(), rows)
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn recent_drops_a_review_about_a_locked_cast_until_the_viewer_follows() {
    let fx = Fixture::new();
    let reviews = [review(1, GUEST, LOCKED_CAST), review(2, GUEST, OPEN_CAST)];

    assert_eq!(recent(&fx, VIEWER, &reviews).await, vec![review_id(2)]);

    fx.follow(VIEWER, LOCKED_CAST);

    assert_eq!(
        recent(&fx, VIEWER, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn recent_keeps_the_review_of_a_locked_guest_about_an_unlocked_cast() {
    let fx = Fixture::new();
    let reviews = [
        review(1, LOCKED_GUEST, OPEN_CAST),
        review(2, GUEST, OPEN_CAST),
    ];

    assert_eq!(
        recent(&fx, VIEWER, &reviews).await,
        vec![review_id(1), review_id(2)]
    );
}

#[tokio::test]
async fn recent_drops_a_review_with_a_blocked_party() {
    let fx = Fixture::new();
    fx.block(VIEWER, LOCKED_GUEST);
    fx.block(OPEN_CAST, VIEWER);
    fx.follow(VIEWER, LOCKED_CAST);
    let reviews = [
        review(1, LOCKED_GUEST, LOCKED_CAST),
        review(2, GUEST, OPEN_CAST),
        review(3, GUEST, LOCKED_CAST),
    ];

    assert_eq!(recent(&fx, VIEWER, &reviews).await, vec![review_id(3)]);
}

#[tokio::test]
async fn recent_drops_a_review_about_an_inactive_cast() {
    let fx = Fixture::new();
    fx.disable(OPEN_CAST);
    let reviews = [review(1, GUEST, OPEN_CAST)];

    assert!(recent(&fx, VIEWER, &reviews).await.is_empty());
}

#[tokio::test]
async fn recent_keeps_a_review_about_a_locked_viewer() {
    let fx = Fixture::new();
    let reviews = [review(1, GUEST, LOCKED_CAST)];

    assert_eq!(recent(&fx, LOCKED_CAST, &reviews).await, vec![review_id(1)]);
}

#[tokio::test]
async fn recent_returns_nothing_for_no_reviews_without_lookups() {
    let fx = Fixture::new();
    fail_every_lookup(&fx);

    assert!(recent(&fx, VIEWER, &[]).await.is_empty());
}

#[tokio::test]
async fn readable_refuses_a_review_on_a_locked_cast_to_a_viewer_who_cannot_pass() {
    let fx = Fixture::new();
    let from_guest = review(1, GUEST, LOCKED_CAST);
    let from_locked_guest = review(2, LOCKED_GUEST, LOCKED_CAST);

    assert!(!readable(&fx, VIEWER, &from_guest).await);
    assert!(!readable(&fx, VIEWER, &from_locked_guest).await);

    fx.follow(VIEWER, LOCKED_GUEST);

    assert!(!readable(&fx, VIEWER, &from_locked_guest).await);
}

#[tokio::test]
async fn readable_accepts_a_review_one_of_the_lists_would_show() {
    let fx = Fixture::new();
    let about_open = review(1, LOCKED_GUEST, OPEN_CAST);
    let about_locked = review(2, GUEST, LOCKED_CAST);
    let plain = review(3, GUEST, OPEN_CAST);

    assert!(readable(&fx, VIEWER, &about_open).await);
    assert!(readable(&fx, VIEWER, &plain).await);
    assert!(!readable(&fx, VIEWER, &about_locked).await);

    fx.follow(VIEWER, LOCKED_CAST);

    assert!(readable(&fx, VIEWER, &about_locked).await);
}

#[tokio::test]
async fn readable_accepts_a_review_for_its_target_cast() {
    let fx = Fixture::new();

    assert!(readable(&fx, LOCKED_CAST, &review(1, LOCKED_GUEST, LOCKED_CAST)).await);
}

#[tokio::test]
async fn readable_accepts_through_the_author_page_when_the_target_is_inactive() {
    let fx = Fixture::new();
    fx.disable(OPEN_CAST);

    assert!(readable(&fx, VIEWER, &review(1, GUEST, OPEN_CAST)).await);
}

#[tokio::test]
async fn readable_refuses_a_review_whose_parties_are_both_inactive() {
    let fx = Fixture::new();
    fx.disable(GUEST);
    fx.disable(OPEN_CAST);

    assert!(!readable(&fx, VIEWER, &review(1, GUEST, OPEN_CAST)).await);
}

#[tokio::test]
async fn readable_refuses_a_review_by_an_author_the_viewer_blocks() {
    let fx = Fixture::new();
    fx.block(VIEWER, GUEST);

    assert!(!readable(&fx, VIEWER, &review(1, GUEST, OPEN_CAST)).await);
}

#[tokio::test]
async fn owner_shown_for_the_owner_itself() {
    let fx = Fixture::new();

    assert!(owner_shown(&fx, LOCKED_CAST, LOCKED_CAST).await);
}

#[tokio::test]
async fn owner_shown_requires_an_approved_follow_of_a_locked_owner() {
    let fx = Fixture::new();

    assert!(!owner_shown(&fx, VIEWER, LOCKED_CAST).await);

    fx.request_follow(VIEWER, LOCKED_CAST);

    assert!(!owner_shown(&fx, VIEWER, LOCKED_CAST).await);

    fx.follow(VIEWER, LOCKED_CAST);

    assert!(owner_shown(&fx, VIEWER, LOCKED_CAST).await);
}

#[tokio::test]
async fn owner_shown_hides_an_owner_who_blocks_the_viewer_or_is_inactive() {
    let fx = Fixture::new();
    fx.block(OPEN_CAST, VIEWER);
    fx.disable(GUEST);

    assert!(!owner_shown(&fx, VIEWER, OPEN_CAST).await);
    assert!(!owner_shown(&fx, VIEWER, GUEST).await);
}

#[tokio::test]
async fn lock_passable_checks_only_the_lock() {
    let fx = Fixture::new();
    fx.block(OPEN_CAST, VIEWER);
    fx.block(LOCKED_CAST, VIEWER);
    fx.follow(VIEWER, LOCKED_CAST);

    assert!(lock_passable(&fx, VIEWER, OPEN_CAST).await);
    assert!(lock_passable(&fx, VIEWER, LOCKED_CAST).await);
    assert!(!lock_passable(&fx, VIEWER, LOCKED_GUEST).await);
}

#[tokio::test]
async fn blocked_in_either_direction() {
    let fx = Fixture::new();
    fx.block(VIEWER, GUEST);
    fx.block(OPEN_CAST, VIEWER);
    let filter = fx.filter_visible_reviews();

    assert!(
        filter
            .blocked(VIEWER.profile_id(), GUEST.profile_id())
            .await
            .unwrap()
    );
    assert!(
        filter
            .blocked(VIEWER.profile_id(), OPEN_CAST.profile_id())
            .await
            .unwrap()
    );
    assert!(
        !filter
            .blocked(VIEWER.profile_id(), LOCKED_CAST.profile_id())
            .await
            .unwrap()
    );
}
