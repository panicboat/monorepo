use application::review::use_cases::{
    AddReviewEvent, AddReviewEventError, CreateReview, CreateReviewError, DeleteReview,
    DeleteReviewError, DeleteReviewEvent, DeleteReviewEventError, GetReview, GetReviewError,
    ListMyReviews, ListMyReviewsError, ListRecentReviews, ListRecentReviewsError,
    ListReviewsByAuthor, ListReviewsByAuthorError, ListReviewsByTarget, ListReviewsByTargetError,
    UpdateReviewEvent, UpdateReviewEventError, UpdateReviewRating, UpdateReviewRatingError,
};
use application::shared::Cursor;
use async_trait::async_trait;
use domain::review::values::{RawEventInput, RawEventMedia, Stage};
use tonic::{Request, Response, Status};

use crate::grpc::review::presenters::ReviewPresenter;
use crate::grpc::shared::caller::acting_profile;
use crate::grpc::shared::status::unexpected;
use crate::grpc::stub::review::v1 as pb;
use crate::grpc::stub::review::v1::review_service_server::ReviewService;

const SERVICE: &str = "review.v1.review_service";

pub struct ReviewHandler {
    create_review: CreateReview,
    get_review: GetReview,
    update_review_rating: UpdateReviewRating,
    delete_review: DeleteReview,
    add_review_event: AddReviewEvent,
    update_review_event: UpdateReviewEvent,
    delete_review_event: DeleteReviewEvent,
    list_reviews_by_target: ListReviewsByTarget,
    list_reviews_by_author: ListReviewsByAuthor,
    list_my_reviews: ListMyReviews,
    list_recent_reviews: ListRecentReviews,
}

impl ReviewHandler {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        create_review: CreateReview,
        get_review: GetReview,
        update_review_rating: UpdateReviewRating,
        delete_review: DeleteReview,
        add_review_event: AddReviewEvent,
        update_review_event: UpdateReviewEvent,
        delete_review_event: DeleteReviewEvent,
        list_reviews_by_target: ListReviewsByTarget,
        list_reviews_by_author: ListReviewsByAuthor,
        list_my_reviews: ListMyReviews,
        list_recent_reviews: ListRecentReviews,
    ) -> ReviewHandler {
        ReviewHandler {
            create_review,
            get_review,
            update_review_rating,
            delete_review,
            add_review_event,
            update_review_event,
            delete_review_event,
            list_reviews_by_target,
            list_reviews_by_author,
            list_my_reviews,
            list_recent_reviews,
        }
    }
}

#[async_trait]
impl ReviewService for ReviewHandler {
    async fn create_review(
        &self,
        request: Request<pb::CreateReviewRequest>,
    ) -> Result<Response<pb::CreateReviewResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .create_review
            .call(
                acting,
                &message.target_profile_id,
                rating_from(message.rating),
                event_from(message.event),
            )
            .await
            .map_err(|error| match error {
                CreateReviewError::Forbidden(message) => Status::permission_denied(message),
                CreateReviewError::Invalid(message) => Status::invalid_argument(message),
                CreateReviewError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::CreateReviewResponse {
            review: Some(ReviewPresenter::review(&view)),
        }))
    }

    async fn get_review(
        &self,
        request: Request<pb::GetReviewRequest>,
    ) -> Result<Response<pb::GetReviewResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .get_review
            .call(acting, &message.review_id)
            .await
            .map_err(|error| match error {
                GetReviewError::Invalid(message) => Status::invalid_argument(message),
                GetReviewError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::GetReviewResponse {
            review: Some(ReviewPresenter::review(&view)),
        }))
    }

    async fn update_review_rating(
        &self,
        request: Request<pb::UpdateReviewRatingRequest>,
    ) -> Result<Response<pb::UpdateReviewRatingResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .update_review_rating
            .call(acting, &message.review_id, rating_from(message.rating))
            .await
            .map_err(|error| match error {
                UpdateReviewRatingError::Forbidden(message) => Status::permission_denied(message),
                UpdateReviewRatingError::Invalid(message) => Status::invalid_argument(message),
                UpdateReviewRatingError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::UpdateReviewRatingResponse {
            review: Some(ReviewPresenter::review(&view)),
        }))
    }

    async fn delete_review(
        &self,
        request: Request<pb::DeleteReviewRequest>,
    ) -> Result<Response<pb::DeleteReviewResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.delete_review
            .call(acting, &message.review_id)
            .await
            .map_err(|error| match error {
                DeleteReviewError::Forbidden(message) => Status::permission_denied(message),
                DeleteReviewError::Invalid(message) => Status::invalid_argument(message),
                DeleteReviewError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::DeleteReviewResponse {}))
    }

    async fn add_review_event(
        &self,
        request: Request<pb::AddReviewEventRequest>,
    ) -> Result<Response<pb::AddReviewEventResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .add_review_event
            .call(acting, &message.review_id, event_from(message.event))
            .await
            .map_err(|error| match error {
                AddReviewEventError::Forbidden(message) => Status::permission_denied(message),
                AddReviewEventError::Invalid(message) => Status::invalid_argument(message),
                AddReviewEventError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::AddReviewEventResponse {
            review: Some(ReviewPresenter::review(&view)),
        }))
    }

    async fn update_review_event(
        &self,
        request: Request<pb::UpdateReviewEventRequest>,
    ) -> Result<Response<pb::UpdateReviewEventResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .update_review_event
            .call(acting, &message.event_id, event_from(message.event))
            .await
            .map_err(|error| match error {
                UpdateReviewEventError::Forbidden(message) => Status::permission_denied(message),
                UpdateReviewEventError::Invalid(message) => Status::invalid_argument(message),
                UpdateReviewEventError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::UpdateReviewEventResponse {
            review: Some(ReviewPresenter::review(&view)),
        }))
    }

    async fn delete_review_event(
        &self,
        request: Request<pb::DeleteReviewEventRequest>,
    ) -> Result<Response<pb::DeleteReviewEventResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let remaining = self
            .delete_review_event
            .call(acting, &message.event_id)
            .await
            .map_err(|error| match error {
                DeleteReviewEventError::Forbidden(message) => Status::permission_denied(message),
                DeleteReviewEventError::Invalid(message) => Status::invalid_argument(message),
                DeleteReviewEventError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::DeleteReviewEventResponse {
            review: remaining.as_ref().map(ReviewPresenter::review),
        }))
    }

    async fn list_reviews_by_target(
        &self,
        request: Request<pb::ListReviewsByTargetRequest>,
    ) -> Result<Response<pb::ListReviewsByTargetResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let listed = self
            .list_reviews_by_target
            .call(
                acting,
                &message.target_profile_id,
                message.limit,
                cursor_from(message.cursor),
            )
            .await
            .map_err(|error| match error {
                ListReviewsByTargetError::Invalid(message) => Status::invalid_argument(message),
                ListReviewsByTargetError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::ListReviewsByTargetResponse {
            reviews: ReviewPresenter::reviews(&listed.page),
            next_cursor: ReviewPresenter::next_cursor(&listed.page),
            has_more: listed.page.has_more,
            summary: Some(pb::RatingSummary {
                average_rating: listed.summary.average_rating,
                rater_count: listed.summary.rater_count,
                review_count: listed.summary.review_count,
            }),
            hidden_by_lock: listed.hidden_by_lock,
        }))
    }

    async fn list_reviews_by_author(
        &self,
        request: Request<pb::ListReviewsByAuthorRequest>,
    ) -> Result<Response<pb::ListReviewsByAuthorResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let listed = self
            .list_reviews_by_author
            .call(
                acting,
                &message.author_profile_id,
                message.limit,
                cursor_from(message.cursor),
            )
            .await
            .map_err(|error| match error {
                ListReviewsByAuthorError::Invalid(message) => Status::invalid_argument(message),
                ListReviewsByAuthorError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::ListReviewsByAuthorResponse {
            reviews: ReviewPresenter::reviews(&listed.page),
            next_cursor: ReviewPresenter::next_cursor(&listed.page),
            has_more: listed.page.has_more,
            hidden_by_lock: listed.hidden_by_lock,
        }))
    }

    async fn list_my_reviews(
        &self,
        request: Request<pb::ListMyReviewsRequest>,
    ) -> Result<Response<pb::ListMyReviewsResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let listed = self
            .list_my_reviews
            .call(acting, message.limit, cursor_from(message.cursor))
            .await
            .map_err(|error| match error {
                ListMyReviewsError::Forbidden(message) => Status::permission_denied(message),
                ListMyReviewsError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::ListMyReviewsResponse {
            reviews: ReviewPresenter::reviews(&listed.page),
            next_cursor: ReviewPresenter::next_cursor(&listed.page),
            has_more: listed.page.has_more,
            counts: Some(pb::ReviewCounts {
                total_count: listed.counts.total,
                unrated_count: listed.counts.unrated,
            }),
        }))
    }

    async fn list_recent_reviews(
        &self,
        request: Request<pb::ListRecentReviewsRequest>,
    ) -> Result<Response<pb::ListRecentReviewsResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let page = self
            .list_recent_reviews
            .call(acting, message.limit, cursor_from(message.cursor))
            .await
            .map_err(|error| match error {
                ListRecentReviewsError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::ListRecentReviewsResponse {
            reviews: ReviewPresenter::reviews(&page),
            next_cursor: ReviewPresenter::next_cursor(&page),
            has_more: page.has_more,
        }))
    }
}

fn rating_from(value: i32) -> Option<i32> {
    (value != 0).then_some(value)
}

fn cursor_from(value: String) -> Option<Cursor> {
    (!value.is_empty()).then(|| Cursor::new(value))
}

fn event_from(input: Option<pb::ReviewEventInput>) -> RawEventInput {
    // FALLBACK: A missing event reads as an empty one, which the event validation rejects.
    let input = input.unwrap_or_default();
    RawEventInput {
        stage: stage_from(input.stage),
        outcome: input.outcome,
        tags: input.tags,
        note: input.note,
        occurred_on: input.occurred_on,
        media: input
            .media
            .into_iter()
            .map(|media| RawEventMedia {
                media_id: media.media_id,
                media_type: media.media_type,
            })
            .collect(),
    }
}

fn stage_from(value: i32) -> Option<Stage> {
    match pb::ReviewStage::try_from(value) {
        Ok(pb::ReviewStage::Reservation) => Some(Stage::Reservation),
        Ok(pb::ReviewStage::Service) => Some(Stage::Service),
        Ok(pb::ReviewStage::Aftercare) => Some(Stage::Aftercare),
        Ok(pb::ReviewStage::Unspecified) | Err(_) => None,
    }
}
