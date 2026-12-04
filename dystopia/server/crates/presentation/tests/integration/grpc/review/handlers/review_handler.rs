use std::convert::Infallible;
use std::sync::atomic::Ordering;

use presentation::grpc::stub::review::v1 as pb;
use tonic::body::Body;
use tonic::codegen::{Service as TowerService, http};
use tonic::{Code, Status};

use crate::grpc::review::support::{
    Actor, CAST, GUEST, LOCKED_GUEST, OTHER_GUEST, PRIVATE_CAST, ReviewHarness, booked, satisfied,
};
use crate::support::with_headers;

const UNKNOWN_ID: &str = "0190a000-0000-7000-8000-0000000000ff";
const MEDIA: &str = "0190a000-0000-7000-8000-0000000000e1";

fn assert_status(status: &Status, code: Code, message: &str, scenario: &str) {
    assert_eq!(status.code(), code, "{scenario}: {status:?}");
    assert_eq!(status.message(), message, "{scenario}: {status:?}");
}

fn with_media(event: pb::ReviewEventInput) -> pb::ReviewEventInput {
    pb::ReviewEventInput {
        media: vec![pb::ReviewEventMedia {
            media_id: MEDIA.to_string(),
            media_type: "image".to_string(),
            url: String::new(),
            thumbnail_url: String::new(),
        }],
        ..event
    }
}

impl ReviewHarness {
    async fn try_create(
        &self,
        actor: Actor,
        target: &str,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::CreateReviewRequest {
            target_profile_id: target.to_string(),
            rating: 0,
            event: Some(event),
        };
        let response = self
            .client()
            .create_review(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn get(&self, actor: Actor, review_id: &str) -> Result<pb::Review, Status> {
        let message = pb::GetReviewRequest {
            review_id: review_id.to_string(),
        };
        let response = self
            .client()
            .get_review(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn rate(&self, actor: Actor, review_id: &str, rating: i32) -> Result<pb::Review, Status> {
        let message = pb::UpdateReviewRatingRequest {
            review_id: review_id.to_string(),
            rating,
        };
        let response = self
            .client()
            .update_review_rating(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn delete(&self, actor: Actor, review_id: &str) -> Result<(), Status> {
        let message = pb::DeleteReviewRequest {
            review_id: review_id.to_string(),
        };
        self.client()
            .delete_review(self.request(actor, message))
            .await?;
        Ok(())
    }

    async fn add_event(
        &self,
        actor: Actor,
        review_id: &str,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::AddReviewEventRequest {
            review_id: review_id.to_string(),
            event: Some(event),
        };
        let response = self
            .client()
            .add_review_event(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn update_event(
        &self,
        actor: Actor,
        event_id: &str,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::UpdateReviewEventRequest {
            event_id: event_id.to_string(),
            event: Some(event),
        };
        let response = self
            .client()
            .update_review_event(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn delete_event(
        &self,
        actor: Actor,
        event_id: &str,
    ) -> Result<Option<pb::Review>, Status> {
        let message = pb::DeleteReviewEventRequest {
            event_id: event_id.to_string(),
        };
        let response = self
            .client()
            .delete_review_event(self.request(actor, message))
            .await?;
        Ok(response.into_inner().review)
    }

    async fn by_target(
        &self,
        actor: Actor,
        target: &str,
    ) -> Result<pb::ListReviewsByTargetResponse, Status> {
        let message = pb::ListReviewsByTargetRequest {
            target_profile_id: target.to_string(),
            limit: 0,
            cursor: String::new(),
        };
        let response = self
            .client()
            .list_reviews_by_target(self.request(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn by_author(
        &self,
        actor: Actor,
        author: &str,
    ) -> Result<pb::ListReviewsByAuthorResponse, Status> {
        let message = pb::ListReviewsByAuthorRequest {
            author_profile_id: author.to_string(),
            limit: 0,
            cursor: String::new(),
        };
        let response = self
            .client()
            .list_reviews_by_author(self.request(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn mine(&self, actor: Actor) -> Result<pb::ListMyReviewsResponse, Status> {
        let message = pb::ListMyReviewsRequest {
            limit: 0,
            cursor: String::new(),
        };
        let response = self
            .client()
            .list_my_reviews(self.request(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn recent(&self, actor: Actor) -> Result<pb::ListRecentReviewsResponse, Status> {
        let message = pb::ListRecentReviewsRequest {
            limit: 0,
            cursor: String::new(),
        };
        let response = self
            .client()
            .list_recent_reviews(self.request(actor, message))
            .await?;
        Ok(response.into_inner())
    }
}

#[tokio::test]
async fn creates_a_review_by_the_acting_profile() {
    let harness = ReviewHarness::new();

    let review = harness.create(GUEST, CAST, 0).await;

    assert_eq!(review.rating, 0);
    assert_eq!(review.author_profile_id, GUEST.profile);
    assert_eq!(review.target.unwrap().username, "cast_one");
    assert!(review.is_mine);
    assert_eq!(review.events[0].stage, pb::ReviewStage::Reservation as i32);
}

#[tokio::test]
async fn marks_a_private_cast_target_as_private_in_its_summary() {
    let harness = ReviewHarness::new();

    let review = harness.create(GUEST, PRIVATE_CAST, 0).await;

    let target = review.target.unwrap();
    assert_eq!(target.username, "private_cast");
    assert!(target.is_private);
    assert!(!review.author.unwrap().is_private);
}

#[tokio::test]
async fn refuses_a_cast_with_permission_denied_and_a_guest_target_with_invalid_argument() {
    let harness = ReviewHarness::new();

    let by_cast = harness
        .try_create(CAST, CAST.profile, booked())
        .await
        .unwrap_err();
    let to_guest = harness
        .try_create(GUEST, OTHER_GUEST.profile, booked())
        .await
        .unwrap_err();

    assert_eq!(by_cast.code(), Code::PermissionDenied);
    assert_eq!(to_guest.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn rates_a_review_then_lists_it_with_the_summary_for_the_cast() {
    let harness = ReviewHarness::new();
    let id = harness.create(GUEST, CAST, 0).await.id;

    let rated = harness.rate(GUEST, &id, 4).await.unwrap();
    let listed = harness.by_target(CAST, CAST.profile).await.unwrap();
    let by_cast = harness.rate(CAST, &id, 1).await.unwrap_err();

    assert_eq!(rated.rating, 4);
    let ids: Vec<&str> = listed
        .reviews
        .iter()
        .map(|review| review.id.as_str())
        .collect();
    assert_eq!(ids, [id.as_str()]);
    assert_eq!(
        listed.summary,
        Some(pb::RatingSummary {
            average_rating: 4.0,
            rater_count: 1,
            review_count: 1,
        })
    );
    assert_eq!(by_cast.code(), Code::PermissionDenied);
}

#[tokio::test]
async fn has_no_close_or_reopen_rpc() {
    let harness = ReviewHarness::new();
    let mut service = harness.service();

    for path in [
        "/review.v1.ReviewService/CloseReview",
        "/review.v1.ReviewService/ReopenReview",
    ] {
        let request = http::Request::builder()
            .uri(path)
            .header("content-type", "application/grpc")
            .header("x-user-id", GUEST.account)
            .header("x-profile-id", GUEST.profile)
            .body(Body::empty())
            .unwrap();

        let response: Result<_, Infallible> = TowerService::call(&mut service, request).await;

        let status = Status::from_header_map(response.unwrap().headers()).unwrap();
        assert_eq!(status.code(), Code::Unimplemented, "{path}");
    }
}

#[tokio::test]
async fn lists_the_authors_the_viewers_own_and_the_recent_reviews() {
    let harness = ReviewHarness::new();
    let id = harness.create(GUEST, CAST, 0).await.id;

    let by_author = harness.by_author(GUEST, GUEST.profile).await.unwrap();
    let mine = harness.mine(GUEST).await.unwrap();
    let recent = harness.recent(GUEST).await.unwrap();

    for (scenario, reviews) in [
        ("by author", &by_author.reviews),
        ("mine", &mine.reviews),
        ("recent", &recent.reviews),
    ] {
        let ids: Vec<&str> = reviews.iter().map(|review| review.id.as_str()).collect();
        assert_eq!(ids, [id.as_str()], "{scenario}");
    }
    assert_eq!(
        mine.counts,
        Some(pb::ReviewCounts {
            total_count: 1,
            unrated_count: 1,
        })
    );
}

#[tokio::test]
async fn sets_hidden_by_lock_on_the_target_and_author_lists_for_a_viewer_who_cannot_pass() {
    let harness = ReviewHarness::new();
    harness.create(LOCKED_GUEST, CAST, 0).await;

    let by_locked_target = harness
        .by_target(GUEST, PRIVATE_CAST.profile)
        .await
        .unwrap();
    let by_locked_author = harness
        .by_author(GUEST, LOCKED_GUEST.profile)
        .await
        .unwrap();
    let by_open_target = harness.by_target(GUEST, CAST.profile).await.unwrap();

    assert!(by_locked_target.hidden_by_lock);
    assert!(by_locked_author.hidden_by_lock);
    assert!(by_locked_author.reviews.is_empty());
    assert!(!by_open_target.hidden_by_lock);
    assert_eq!(by_open_target.reviews.len(), 1);

    harness.follow(GUEST, LOCKED_GUEST);

    let followed = harness
        .by_author(GUEST, LOCKED_GUEST.profile)
        .await
        .unwrap();
    assert!(!followed.hidden_by_lock);
    assert_eq!(followed.reviews.len(), 1);
}

#[tokio::test]
async fn keeps_the_id_and_the_summary_of_a_locked_author_out_of_the_proto_for_a_viewer_who_cannot_pass_the_lock()
 {
    let harness = ReviewHarness::new();
    let created = harness.create(LOCKED_GUEST, CAST, 0).await;

    assert_eq!(created.author_profile_id, LOCKED_GUEST.profile);
    assert_eq!(created.author.as_ref().unwrap().username, "locked_guest");
    assert!(!created.author_hidden);
    let listed = harness
        .by_target(GUEST, CAST.profile)
        .await
        .unwrap()
        .reviews;
    let single = harness.get(GUEST, &created.id).await.unwrap();
    for review in [&listed[0], &single] {
        assert_eq!(review.author_profile_id, "");
        assert_eq!(review.author, None);
        assert!(review.author_hidden);
        assert_eq!(review.target.as_ref().unwrap().username, "cast_one");
    }

    harness.follow(GUEST, LOCKED_GUEST);

    let listed = harness
        .by_target(GUEST, CAST.profile)
        .await
        .unwrap()
        .reviews;
    let single = harness.get(GUEST, &created.id).await.unwrap();
    for review in [&listed[0], &single] {
        assert_eq!(review.author_profile_id, LOCKED_GUEST.profile);
        assert_eq!(review.author.as_ref().unwrap().username, "locked_guest");
        assert!(!review.author_hidden);
    }
}

#[tokio::test]
async fn adds_updates_and_deletes_events() {
    let harness = ReviewHarness::new();
    let id = harness.create(GUEST, CAST, 0).await.id;

    let added = harness.add_event(GUEST, &id, satisfied()).await.unwrap();
    let added_event = added
        .events
        .iter()
        .find(|event| event.stage == pb::ReviewStage::Service as i32)
        .unwrap()
        .id
        .clone();
    let changed = pb::ReviewEventInput {
        outcome: "completed_with_issues".to_string(),
        ..satisfied()
    };
    let updated = harness
        .update_event(GUEST, &added_event, changed)
        .await
        .unwrap();
    let remaining = harness
        .delete_event(GUEST, &added_event)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(added.events.len(), 2);
    let outcome = updated
        .events
        .iter()
        .find(|event| event.id == added_event)
        .map(|event| event.outcome.as_str());
    assert_eq!(outcome, Some("completed_with_issues"));
    assert_eq!(remaining.events.len(), 1);

    let emptied = harness
        .delete_event(GUEST, &remaining.events[0].id)
        .await
        .unwrap();
    assert_eq!(emptied, None);
}

#[tokio::test]
async fn carries_the_media_of_a_service_event_in_and_out_of_the_proto() {
    let harness = ReviewHarness::new();
    harness.upload_media(GUEST, MEDIA);

    let review = harness
        .try_create(GUEST, CAST.profile, with_media(satisfied()))
        .await
        .unwrap();
    let fetched = harness.get(GUEST, &review.id).await.unwrap();

    for (scenario, review) in [("created", &review), ("fetched", &fetched)] {
        let media = &review.events[0].media;
        let ids: Vec<&str> = media.iter().map(|item| item.media_id.as_str()).collect();
        assert_eq!(ids, [MEDIA], "{scenario}");
        assert_eq!(media[0].media_type, "image", "{scenario}");
        assert!(!media[0].url.is_empty(), "{scenario}");
        assert_eq!(media[0].thumbnail_url, "", "{scenario}");
    }
}

#[tokio::test]
async fn refuses_media_on_a_reservation_event_with_invalid_argument() {
    let harness = ReviewHarness::new();
    harness.upload_media(GUEST, MEDIA);

    let status = harness
        .try_create(GUEST, CAST.profile, with_media(booked()))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn reads_the_stage_of_the_message() {
    let harness = ReviewHarness::new();
    for (stage, outcome, expected) in [
        (
            pb::ReviewStage::Reservation as i32,
            "booked",
            Ok(pb::ReviewStage::Reservation),
        ),
        (
            pb::ReviewStage::Service as i32,
            "satisfied",
            Ok(pb::ReviewStage::Service),
        ),
        (
            pb::ReviewStage::Aftercare as i32,
            "closed_without_issues",
            Ok(pb::ReviewStage::Aftercare),
        ),
        (
            pb::ReviewStage::Unspecified as i32,
            "booked",
            Err("Unknown stage"),
        ),
        (99, "booked", Err("Unknown stage")),
    ] {
        let event = pb::ReviewEventInput {
            stage,
            outcome: outcome.to_string(),
            tags: Vec::new(),
            ..booked()
        };
        let result = harness.try_create(GUEST, CAST.profile, event).await;
        match expected {
            Ok(returned) => assert_eq!(result.unwrap().events[0].stage, returned as i32),
            Err(message) => assert_status(
                &result.unwrap_err(),
                Code::InvalidArgument,
                message,
                &format!("stage {stage}"),
            ),
        }
    }
}

#[tokio::test]
async fn reads_a_zero_rating_as_unrated() {
    let harness = ReviewHarness::new();
    let id = harness.create(GUEST, CAST, 3).await.id;

    let cleared = harness.rate(GUEST, &id, 0).await.unwrap();

    assert_eq!(cleared.rating, 0);
    let mine = harness.mine(GUEST).await.unwrap();
    assert_eq!(mine.counts.unwrap().unrated_count, 1);
}

#[tokio::test]
async fn reads_an_empty_cursor_as_the_first_page() {
    let harness = ReviewHarness::new();
    harness.create(GUEST, CAST, 0).await;
    harness.create(GUEST, PRIVATE_CAST, 0).await;

    let first = harness
        .client()
        .list_my_reviews(harness.request(
            GUEST,
            pb::ListMyReviewsRequest {
                limit: 1,
                cursor: String::new(),
            },
        ))
        .await
        .unwrap()
        .into_inner();
    assert!(first.has_more);
    assert!(!first.next_cursor.is_empty());
    let second = harness
        .client()
        .list_my_reviews(harness.request(
            GUEST,
            pb::ListMyReviewsRequest {
                limit: 1,
                cursor: first.next_cursor,
            },
        ))
        .await
        .unwrap()
        .into_inner();
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, "");
    assert_ne!(second.reviews[0].id, first.reviews[0].id);
}

#[tokio::test]
async fn every_use_case_error_maps_to_ruby_status() {
    const GUEST_ONLY: &str = "Guest only";
    const REVIEW_NOT_FOUND: &str = "Review not found";
    const EVENT_NOT_FOUND: &str = "Event not found";
    const UNKNOWN_PROFILE: &str = "Unknown profile";
    const INTERNAL: &str = "Internal error";

    let harness = ReviewHarness::new();
    let review = harness.create(GUEST, CAST, 0).await;
    let event = review.events[0].id.clone();

    let cases: Vec<(&str, Result<(), Status>, Code, &str)> = vec![
        (
            "CreateReview Forbidden",
            harness
                .try_create(CAST, CAST.profile, booked())
                .await
                .map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "CreateReview Invalid",
            harness
                .try_create(GUEST, OTHER_GUEST.profile, booked())
                .await
                .map(drop),
            Code::InvalidArgument,
            "Target must be a cast",
        ),
        (
            "GetReview Invalid",
            harness.get(GUEST, UNKNOWN_ID).await.map(drop),
            Code::InvalidArgument,
            REVIEW_NOT_FOUND,
        ),
        (
            "UpdateReviewRating Forbidden",
            harness.rate(CAST, &review.id, 4).await.map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "UpdateReviewRating Invalid",
            harness.rate(GUEST, UNKNOWN_ID, 4).await.map(drop),
            Code::InvalidArgument,
            REVIEW_NOT_FOUND,
        ),
        (
            "DeleteReview Forbidden",
            harness.delete(CAST, &review.id).await,
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "DeleteReview Invalid",
            harness.delete(GUEST, UNKNOWN_ID).await,
            Code::InvalidArgument,
            REVIEW_NOT_FOUND,
        ),
        (
            "AddReviewEvent Forbidden",
            harness
                .add_event(CAST, &review.id, satisfied())
                .await
                .map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "AddReviewEvent Invalid",
            harness
                .add_event(GUEST, UNKNOWN_ID, satisfied())
                .await
                .map(drop),
            Code::InvalidArgument,
            REVIEW_NOT_FOUND,
        ),
        (
            "UpdateReviewEvent Forbidden",
            harness
                .update_event(CAST, &event, satisfied())
                .await
                .map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "UpdateReviewEvent Invalid",
            harness
                .update_event(GUEST, UNKNOWN_ID, satisfied())
                .await
                .map(drop),
            Code::InvalidArgument,
            EVENT_NOT_FOUND,
        ),
        (
            "DeleteReviewEvent Forbidden",
            harness.delete_event(CAST, &event).await.map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
        (
            "DeleteReviewEvent Invalid",
            harness.delete_event(GUEST, UNKNOWN_ID).await.map(drop),
            Code::InvalidArgument,
            EVENT_NOT_FOUND,
        ),
        (
            "ListReviewsByTarget Invalid",
            harness.by_target(GUEST, "not-a-uuid").await.map(drop),
            Code::InvalidArgument,
            UNKNOWN_PROFILE,
        ),
        (
            "ListReviewsByAuthor Invalid",
            harness.by_author(GUEST, "not-a-uuid").await.map(drop),
            Code::InvalidArgument,
            UNKNOWN_PROFILE,
        ),
        (
            "ListMyReviews Forbidden",
            harness.mine(CAST).await.map(drop),
            Code::PermissionDenied,
            GUEST_ONLY,
        ),
    ];
    for (scenario, result, code, message) in cases {
        assert_status(&result.unwrap_err(), code, message, scenario);
    }

    harness.reviews.erroring.store(true, Ordering::SeqCst);
    let ports: Vec<(&str, Result<(), Status>)> = vec![
        (
            "CreateReview Port",
            harness
                .try_create(GUEST, CAST.profile, booked())
                .await
                .map(drop),
        ),
        (
            "GetReview Port",
            harness.get(GUEST, &review.id).await.map(drop),
        ),
        (
            "UpdateReviewRating Port",
            harness.rate(GUEST, &review.id, 4).await.map(drop),
        ),
        ("DeleteReview Port", harness.delete(GUEST, &review.id).await),
        (
            "AddReviewEvent Port",
            harness
                .add_event(GUEST, &review.id, satisfied())
                .await
                .map(drop),
        ),
        (
            "UpdateReviewEvent Port",
            harness
                .update_event(GUEST, &event, satisfied())
                .await
                .map(drop),
        ),
        (
            "DeleteReviewEvent Port",
            harness.delete_event(GUEST, &event).await.map(drop),
        ),
        (
            "ListReviewsByTarget Port",
            harness.by_target(GUEST, CAST.profile).await.map(drop),
        ),
        (
            "ListReviewsByAuthor Port",
            harness.by_author(GUEST, GUEST.profile).await.map(drop),
        ),
        ("ListMyReviews Port", harness.mine(GUEST).await.map(drop)),
        (
            "ListRecentReviews Port",
            harness.recent(GUEST).await.map(drop),
        ),
    ];
    for (scenario, result) in ports {
        assert_status(&result.unwrap_err(), Code::Internal, INTERNAL, scenario);
    }
}

#[tokio::test]
async fn refuses_every_rpc_without_an_acting_profile() {
    let harness = ReviewHarness::new();
    let mut client = harness.client();

    let statuses = [
        client
            .create_review(with_headers(pb::CreateReviewRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .get_review(with_headers(pb::GetReviewRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .update_review_rating(with_headers(pb::UpdateReviewRatingRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .delete_review(with_headers(pb::DeleteReviewRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .add_review_event(with_headers(pb::AddReviewEventRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .update_review_event(with_headers(pb::UpdateReviewEventRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .delete_review_event(with_headers(pb::DeleteReviewEventRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .list_reviews_by_target(with_headers(pb::ListReviewsByTargetRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .list_reviews_by_author(with_headers(pb::ListReviewsByAuthorRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .list_my_reviews(with_headers(pb::ListMyReviewsRequest::default(), &[]))
            .await
            .unwrap_err(),
        client
            .list_recent_reviews(with_headers(pb::ListRecentReviewsRequest::default(), &[]))
            .await
            .unwrap_err(),
    ];

    for status in statuses {
        assert_status(
            &status,
            Code::Unauthenticated,
            "Authentication required",
            "refused",
        );
    }
}
