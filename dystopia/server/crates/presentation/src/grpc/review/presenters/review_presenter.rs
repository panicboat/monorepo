use application::review::use_cases::{EventMediaView, ReviewView};
use application::shared::Page;
use domain::review::entities::ReviewEvent;
use domain::review::values::Stage;

use crate::grpc::profile::presenters::ProfileSummaryPresenter;
use crate::grpc::shared::timestamp::protobuf_timestamp;
use crate::grpc::stub::review::v1 as pb;

pub struct ReviewPresenter;

impl ReviewPresenter {
    pub fn review(view: &ReviewView) -> pb::Review {
        let review = &view.review;
        pb::Review {
            id: review.id.to_string(),
            author_profile_id: if view.author_id_shown {
                review.author_profile.to_string()
            } else {
                String::new()
            },
            author: view.author.as_ref().map(ProfileSummaryPresenter::summary),
            author_hidden: view.author_hidden,
            target_profile_id: review.target_profile.to_string(),
            target: view.target.as_ref().map(ProfileSummaryPresenter::summary),
            is_mine: view.is_mine,
            rating: review.rating.map_or(0, |rating| i32::from(rating.value())),
            events: review
                .events
                .iter()
                .map(|event| ReviewPresenter::event(view, event))
                .collect(),
            created_at: Some(protobuf_timestamp(review.created_at)),
            updated_at: Some(protobuf_timestamp(review.updated_at)),
            last_activity_at: Some(protobuf_timestamp(review.last_activity_at)),
        }
    }

    pub fn reviews(page: &Page<ReviewView>) -> Vec<pb::Review> {
        page.items.iter().map(ReviewPresenter::review).collect()
    }

    pub fn next_cursor(page: &Page<ReviewView>) -> String {
        page.next_cursor
            .as_ref()
            .map_or_else(String::new, |cursor| cursor.as_str().to_string())
    }

    fn stage(stage: Stage) -> pb::ReviewStage {
        match stage {
            Stage::Reservation => pb::ReviewStage::Reservation,
            Stage::Service => pb::ReviewStage::Service,
            Stage::Aftercare => pb::ReviewStage::Aftercare,
        }
    }

    fn event(view: &ReviewView, event: &ReviewEvent) -> pb::ReviewEvent {
        pb::ReviewEvent {
            id: event.id.to_string(),
            stage: ReviewPresenter::stage(event.stage) as i32,
            outcome: event.outcome.clone(),
            tags: event.tags.clone(),
            note: event.note.clone().unwrap_or_default(),
            occurred_on: event.occurred_on.format("%Y-%m-%d").to_string(),
            created_at: Some(protobuf_timestamp(event.created_at)),
            updated_at: Some(protobuf_timestamp(event.updated_at)),
            media: view
                .media
                .get(&event.id)
                .map(|items| items.iter().map(ReviewPresenter::media).collect())
                .unwrap_or_default(),
        }
    }

    fn media(media: &EventMediaView) -> pb::ReviewEventMedia {
        pb::ReviewEventMedia {
            media_id: media.media_id.to_string(),
            media_type: media.kind.name().to_string(),
            url: media.url.clone(),
            // FALLBACK: Use an empty thumbnail_url because media without a thumbnail has none.
            thumbnail_url: media.thumbnail_url.clone().unwrap_or_default(),
        }
    }
}
