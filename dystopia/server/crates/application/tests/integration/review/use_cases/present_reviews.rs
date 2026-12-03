use std::sync::atomic::Ordering;

use application::review::use_cases::{EventMediaView, ReviewView, Viewer};
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::values::Rating;

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_CAST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER,
    event_id, media_id, review, stored_media, with_media,
};

async fn present(fx: &Fixture, review: Review, viewer: Viewer) -> ReviewView {
    let mut views = fx
        .present_reviews()
        .call(vec![review], viewer)
        .await
        .unwrap();
    assert_eq!(views.len(), 1);
    views.remove(0)
}

fn author_of(view: &ReviewView) -> Option<ProfileId> {
    view.author.as_ref().map(|author| author.profile_id)
}

fn target_of(view: &ReviewView) -> Option<ProfileId> {
    view.target.as_ref().map(|target| target.profile_id)
}

fn attachments(view: &ReviewView) -> Vec<MediaId> {
    view.media
        .get(&event_id(1))
        .map(|items| items.iter().map(|item| item.media_id).collect())
        .unwrap_or_default()
}

fn assert_masked(view: &ReviewView) {
    assert_eq!(author_of(view), None);
    assert!(view.author_hidden);
    assert!(!view.author_id_shown);
    assert_eq!(target_of(view), Some(OPEN_CAST.profile_id()));
}

fn assert_shown(view: &ReviewView, author: Actor) {
    assert_eq!(author_of(view), Some(author.profile_id()));
    assert!(!view.author_hidden);
    assert!(view.author_id_shown);
}

fn assert_missing(view: &ReviewView, id_shown: bool) {
    assert_eq!(author_of(view), None);
    assert!(!view.author_hidden);
    assert_eq!(view.author_id_shown, id_shown);
}

fn by_locked_guest() -> Review {
    Review {
        rating: Rating::new(4).ok(),
        ..review(1, LOCKED_GUEST, OPEN_CAST)
    }
}

fn with_photo(review: Review) -> Review {
    with_media(review, &[(media_id(1), MediaKind::Image)])
}

#[tokio::test]
async fn present_masks_a_locked_author_from_a_viewer_who_cannot_pass() {
    let fx = Fixture::new();

    let view = present(&fx, by_locked_guest(), VIEWER.viewer()).await;

    assert_masked(&view);
    assert_eq!(view.review, by_locked_guest());
    assert!(!view.is_mine);
}

#[tokio::test]
async fn present_masks_a_locked_author_from_a_pending_follower() {
    let fx = Fixture::new();
    fx.request_follow(VIEWER, LOCKED_GUEST);

    assert_masked(&present(&fx, by_locked_guest(), VIEWER.viewer()).await);
}

#[tokio::test]
async fn present_masks_a_locked_author_from_a_viewer_without_a_profile() {
    let fx = Fixture::new();
    fx.follow(VIEWER, LOCKED_GUEST);
    let viewer = Viewer {
        account: VIEWER.account_id(),
        profile: None,
    };

    assert_masked(&present(&fx, by_locked_guest(), viewer).await);
}

#[tokio::test]
async fn present_shows_a_locked_author_to_a_follower() {
    let fx = Fixture::new();
    fx.follow(VIEWER, LOCKED_GUEST);

    assert_shown(
        &present(&fx, by_locked_guest(), VIEWER.viewer()).await,
        LOCKED_GUEST,
    );
}

#[tokio::test]
async fn present_shows_a_locked_author_to_the_target_cast() {
    let fx = Fixture::new();

    assert_shown(
        &present(&fx, by_locked_guest(), OPEN_CAST.viewer()).await,
        LOCKED_GUEST,
    );
}

#[tokio::test]
async fn present_shows_a_locked_author_to_the_author_account_on_every_profile() {
    let fx = Fixture::new();
    let without_profile = Viewer {
        account: LOCKED_GUEST.account_id(),
        profile: None,
    };

    for viewer in [
        LOCKED_GUEST.viewer(),
        LOCKED_GUEST_ALT.viewer(),
        without_profile,
    ] {
        let view = present(&fx, by_locked_guest(), viewer).await;

        assert_shown(&view, LOCKED_GUEST);
        assert!(view.is_mine);
    }
}

#[tokio::test]
async fn present_shows_an_unlocked_author() {
    let fx = Fixture::new();

    let view = present(&fx, review(1, GUEST, OPEN_CAST), VIEWER.viewer()).await;

    assert_shown(&view, GUEST);
    assert_eq!(target_of(&view), Some(OPEN_CAST.profile_id()));
    assert!(!view.is_mine);
}

#[tokio::test]
async fn present_reports_an_inactive_locked_author_as_missing_and_withholds_the_id() {
    let fx = Fixture::new();
    fx.disable(LOCKED_GUEST);

    assert_missing(
        &present(&fx, by_locked_guest(), VIEWER.viewer()).await,
        false,
    );
}

#[tokio::test]
async fn present_hides_author_id_from_unrelated_viewer_of_inactive_author() {
    let fx = Fixture::new();
    fx.disable(GUEST);

    let view = present(&fx, review(1, GUEST, OPEN_CAST), VIEWER.viewer()).await;

    assert_missing(&view, false);
}

#[tokio::test]
async fn present_keeps_the_id_of_an_inactive_author_for_the_author_account_and_the_target_cast() {
    let fx = Fixture::new();
    fx.disable(LOCKED_GUEST);

    for viewer in [LOCKED_GUEST_ALT.viewer(), OPEN_CAST.viewer()] {
        assert_missing(&present(&fx, by_locked_guest(), viewer).await, true);
    }
}

#[tokio::test]
async fn present_leaves_out_an_inactive_target() {
    let fx = Fixture::new();
    fx.disable(OPEN_CAST);

    let view = present(&fx, review(1, GUEST, OPEN_CAST), VIEWER.viewer()).await;

    assert_eq!(target_of(&view), None);
    assert_shown(&view, GUEST);
}

#[tokio::test]
async fn present_decides_each_review_of_a_page_on_its_own() {
    let fx = Fixture::new();
    let reviews = vec![
        by_locked_guest(),
        review(2, GUEST, OPEN_CAST),
        review(3, VIEWER, LOCKED_CAST),
    ];

    let views = fx
        .present_reviews()
        .call(reviews.clone(), VIEWER.viewer())
        .await
        .unwrap();

    let ids: Vec<_> = views.iter().map(|view| view.review.id).collect();
    assert_eq!(
        ids,
        reviews.iter().map(|review| review.id).collect::<Vec<_>>()
    );
    assert_masked(&views[0]);
    assert_shown(&views[1], GUEST);
    assert_shown(&views[2], VIEWER);
    assert_eq!(
        views.iter().map(|view| view.is_mine).collect::<Vec<_>>(),
        vec![false, false, true]
    );
}

#[tokio::test]
async fn present_shows_attachments_with_delivery_urls_to_a_reader() {
    let fx = Fixture::new();
    let video = media_id(2);
    fx.store_media(media_id(1));
    fx.media.insert(Media {
        kind: MediaKind::Video,
        thumbnail_key: MediaKey::stored(format!("media/thumbnail/{video}.jpg")),
        ..stored_media(video)
    });
    let review = with_media(
        review(1, GUEST, OPEN_CAST),
        &[(media_id(1), MediaKind::Image), (video, MediaKind::Video)],
    );

    let view = present(&fx, review, OPEN_CAST.viewer()).await;

    assert_eq!(
        view.media.get(&event_id(1)),
        Some(&vec![
            EventMediaView {
                media_id: media_id(1),
                kind: MediaKind::Image,
                url: format!(
                    "http://localhost:3000/uploads/media/image/{}.png",
                    media_id(1)
                ),
                thumbnail_url: None,
            },
            EventMediaView {
                media_id: video,
                kind: MediaKind::Video,
                url: format!("http://localhost:3000/uploads/media/image/{video}.png"),
                thumbnail_url: Some(format!(
                    "http://localhost:3000/uploads/media/thumbnail/{video}.jpg"
                )),
            },
        ])
    );
}

#[tokio::test]
async fn present_omits_media_whose_file_is_missing() {
    let fx = Fixture::new();
    fx.store_media(media_id(2));
    let review = with_media(
        review(1, GUEST, OPEN_CAST),
        &[
            (media_id(1), MediaKind::Image),
            (media_id(2), MediaKind::Image),
        ],
    );

    let view = present(&fx, review, OPEN_CAST.viewer()).await;

    assert_eq!(attachments(&view), vec![media_id(2)]);
}

#[tokio::test]
async fn present_shows_attachments_on_an_inactive_cast_only_to_the_author_account() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));
    fx.disable(OPEN_CAST);
    let review = with_photo(review(1, LOCKED_GUEST_ALT, OPEN_CAST));

    let mine = present(&fx, review.clone(), LOCKED_GUEST.viewer()).await;
    let others = present(&fx, review, VIEWER.viewer()).await;

    assert_eq!(attachments(&mine), vec![media_id(1)]);
    assert!(attachments(&others).is_empty());
}

#[tokio::test]
async fn present_shows_the_attachments_of_an_inactive_author_to_the_target_cast() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));
    fx.disable(GUEST);

    let view = present(
        &fx,
        with_photo(review(1, GUEST, OPEN_CAST)),
        OPEN_CAST.viewer(),
    )
    .await;

    assert!(view.author_id_shown);
    assert_eq!(attachments(&view), vec![media_id(1)]);
}

#[tokio::test]
async fn present_withholds_the_attachments_from_a_viewer_who_is_not_given_the_author_id() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));
    fx.disable(GUEST);

    let view = present(
        &fx,
        with_photo(review(1, GUEST, OPEN_CAST)),
        VIEWER.viewer(),
    )
    .await;

    assert!(!view.author_id_shown);
    assert!(view.media.is_empty());
}

#[tokio::test]
async fn present_withholds_the_attachments_of_a_masked_review_without_resolving_files() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));
    fx.media.erroring_finds.store(true, Ordering::SeqCst);

    let view = present(&fx, with_photo(by_locked_guest()), VIEWER.viewer()).await;

    assert!(view.author_hidden);
    assert!(view.media.is_empty());
    assert!(fx.storage.download_requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn present_shows_the_attachments_of_a_locked_author_to_the_target_cast_and_a_follower() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));
    fx.follow(VIEWER, LOCKED_GUEST);

    for viewer in [OPEN_CAST.viewer(), VIEWER.viewer()] {
        let view = present(&fx, with_photo(by_locked_guest()), viewer).await;

        assert!(!view.author_hidden);
        assert_eq!(attachments(&view), vec![media_id(1)]);
    }
}

#[tokio::test]
async fn present_skips_the_follow_lookup_when_no_author_would_be_masked() {
    let fx = Fixture::new();
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let view = present(&fx, by_locked_guest(), OPEN_CAST.viewer()).await;

    assert_shown(&view, LOCKED_GUEST);
}

#[tokio::test]
async fn present_fails_with_port_when_a_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .present_reviews()
        .call(vec![review(1, GUEST, OPEN_CAST)], VIEWER.viewer())
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn present_returns_nothing_for_no_reviews() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);
    fx.media.erroring_finds.store(true, Ordering::SeqCst);

    let views = fx
        .present_reviews()
        .call(Vec::new(), VIEWER.viewer())
        .await
        .unwrap();

    assert!(views.is_empty());
}

#[tokio::test]
async fn present_one_answers_the_view_of_a_page_of_one() {
    let fx = Fixture::new();
    fx.store_media(media_id(1));

    for (review, viewer) in [
        (with_photo(by_locked_guest()), VIEWER.viewer()),
        (with_photo(by_locked_guest()), OPEN_CAST.viewer()),
        (review(2, GUEST, OPEN_CAST), GUEST.viewer()),
    ] {
        let one = fx
            .present_reviews()
            .one(review.clone(), viewer)
            .await
            .unwrap();

        assert_eq!(one, present(&fx, review, viewer).await);
    }
}

#[tokio::test]
async fn present_one_fails_with_port_when_a_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let result = fx
        .present_reviews()
        .one(review(1, GUEST, OPEN_CAST), GUEST.viewer())
        .await;

    assert!(result.is_err());
}
