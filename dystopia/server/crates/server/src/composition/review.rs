use std::sync::Arc;

use application::review::use_cases::{
    AddReviewEvent, AuthorizeGuest, CreateReview, DeleteReview, DeleteReviewEvent,
    FilterVisibleReviews, GetReview, ListMyReviews, ListRecentReviews, ListReviewsByAuthor,
    ListReviewsByTarget, PresentReviews, UpdateReviewEvent, UpdateReviewRating,
};
use infrastructure::postgres::review::PgReviewRepository;
use infrastructure::system::SystemClock;
use presentation::grpc::review::handlers::ReviewHandler;
use presentation::grpc::stub::review::v1::review_service_server::ReviewServiceServer;
use sqlx::PgPool;

use super::identity::IdentityUseCases;
use super::media::MediaUseCases;
use super::profile::ProfileUseCases;
use super::social::SocialUseCases;

pub struct ReviewUseCases {
    pub create_review: CreateReview,
    pub get_review: GetReview,
    pub update_review_rating: UpdateReviewRating,
    pub delete_review: DeleteReview,
    pub add_review_event: AddReviewEvent,
    pub update_review_event: UpdateReviewEvent,
    pub delete_review_event: DeleteReviewEvent,
    pub list_reviews_by_target: ListReviewsByTarget,
    pub list_reviews_by_author: ListReviewsByAuthor,
    pub list_my_reviews: ListMyReviews,
    pub list_recent_reviews: ListRecentReviews,
}

pub fn use_cases(
    pool: &PgPool,
    identity: &IdentityUseCases,
    media: &MediaUseCases,
    profile: &ProfileUseCases,
    social: &SocialUseCases,
) -> ReviewUseCases {
    let reviews = Arc::new(PgReviewRepository::new(pool.clone()));
    let clock = Arc::new(SystemClock);
    let guest = Arc::new(AuthorizeGuest::new(identity.get_account_role.clone()));
    let filter = Arc::new(FilterVisibleReviews::new(
        profile.list_visible_profile_ids.clone(),
        social.list_reachable_profile_ids.clone(),
        social.list_lock_passable_profile_ids.clone(),
        social.list_blocked_profile_ids.clone(),
    ));
    let present = Arc::new(PresentReviews::new(
        profile.summarize_profiles.clone(),
        social.list_lock_passable_profile_ids.clone(),
        media.get_media_files.clone(),
    ));
    ReviewUseCases {
        create_review: CreateReview::new(
            guest.clone(),
            profile.get_visible_role.clone(),
            profile.same_account.clone(),
            media.select_owned_media_ids.clone(),
            reviews.clone(),
            present.clone(),
            clock.clone(),
        ),
        get_review: GetReview::new(
            reviews.clone(),
            profile.list_visible_profile_ids.clone(),
            filter.clone(),
            present.clone(),
        ),
        update_review_rating: UpdateReviewRating::new(
            guest.clone(),
            reviews.clone(),
            present.clone(),
            clock.clone(),
        ),
        delete_review: DeleteReview::new(
            guest.clone(),
            reviews.clone(),
            media.discard_detached_media.clone(),
        ),
        add_review_event: AddReviewEvent::new(
            guest.clone(),
            media.select_owned_media_ids.clone(),
            reviews.clone(),
            present.clone(),
            clock.clone(),
        ),
        update_review_event: UpdateReviewEvent::new(
            guest.clone(),
            media.select_owned_media_ids.clone(),
            reviews.clone(),
            media.discard_detached_media.clone(),
            present.clone(),
            clock.clone(),
        ),
        delete_review_event: DeleteReviewEvent::new(
            guest.clone(),
            reviews.clone(),
            media.discard_detached_media.clone(),
            present.clone(),
            clock,
        ),
        list_reviews_by_target: ListReviewsByTarget::new(
            reviews.clone(),
            profile.list_visible_profile_ids.clone(),
            filter.clone(),
            present.clone(),
        ),
        list_reviews_by_author: ListReviewsByAuthor::new(
            reviews.clone(),
            profile.list_visible_profile_ids.clone(),
            filter.clone(),
            present.clone(),
        ),
        list_my_reviews: ListMyReviews::new(guest, reviews.clone(), present.clone()),
        list_recent_reviews: ListRecentReviews::new(reviews, filter, present),
    }
}

pub fn service(review: ReviewUseCases) -> ReviewServiceServer<ReviewHandler> {
    ReviewServiceServer::new(ReviewHandler::new(
        review.create_review,
        review.get_review,
        review.update_review_rating,
        review.delete_review,
        review.add_review_event,
        review.update_review_event,
        review.delete_review_event,
        review.list_reviews_by_target,
        review.list_reviews_by_author,
        review.list_my_reviews,
        review.list_recent_reviews,
    ))
}
