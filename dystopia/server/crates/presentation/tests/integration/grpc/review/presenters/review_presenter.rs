use std::collections::HashMap;

use application::profile::use_cases::ProfileSummary;
use application::review::use_cases::{EventMediaView, ReviewView};
use application::shared::{Cursor, Page};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use domain::media::values::{MediaId, MediaKind};
use domain::review::entities::{Review, ReviewEvent};
use domain::review::values::{EventId, EventMedia, Rating, ReviewId, Stage};
use presentation::grpc::review::presenters::ReviewPresenter;
use presentation::grpc::stub::profile::v1 as profile_pb;
use presentation::grpc::stub::review::v1 as pb;

use crate::grpc::review::support::{CAST, GUEST};

const REVIEW: &str = "0190a000-0000-7000-8000-000000001001";
const EVENTS: [&str; 3] = [
    "0190a000-0000-7000-8000-000000002001",
    "0190a000-0000-7000-8000-000000002002",
    "0190a000-0000-7000-8000-000000002003",
];
const MEDIA: [&str; 2] = [
    "0190a000-0000-7000-8000-000000003001",
    "0190a000-0000-7000-8000-000000003002",
];

fn at(nanos: u32) -> DateTime<Utc> {
    Utc.timestamp_opt(1_790_000_000, nanos).unwrap()
}

fn timestamp(nanos: i32) -> Option<prost_types::Timestamp> {
    Some(prost_types::Timestamp {
        seconds: 1_790_000_000,
        nanos,
    })
}

fn event(index: usize, stage: Stage, note: Option<&str>) -> ReviewEvent {
    ReviewEvent {
        id: EventId::parse(EVENTS[index]).unwrap(),
        stage,
        outcome: "other".to_string(),
        tags: vec!["late".to_string()],
        note: note.map(str::to_string),
        occurred_on: NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
        media: MEDIA
            .iter()
            .map(|id| EventMedia {
                id: MediaId::parse(id).unwrap(),
                kind: MediaKind::Image,
            })
            .collect(),
        created_at: at(5),
        updated_at: at(6),
    }
}

fn summary(username: &str) -> ProfileSummary {
    ProfileSummary {
        profile_id: CAST.profile_id(),
        username: username.to_string(),
        display_name: "Cast".to_string(),
        avatar_url: String::new(),
        is_private: false,
        role: 2,
        industry: String::new(),
    }
}

fn view(author_id_shown: bool, rating: Option<i32>) -> ReviewView {
    let first = EventId::parse(EVENTS[0]).unwrap();
    ReviewView {
        review: Review {
            id: ReviewId::parse(REVIEW).unwrap(),
            author_account: GUEST.account_id(),
            author_profile: GUEST.profile_id(),
            target_profile: CAST.profile_id(),
            rating: rating.map(|value| Rating::new(value).unwrap()),
            last_occurred_on: NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
            last_activity_at: at(3),
            created_at: at(1),
            updated_at: at(2),
            events: vec![
                event(0, Stage::Reservation, None),
                event(1, Stage::Service, Some("Late by ten minutes")),
                event(2, Stage::Aftercare, None),
            ],
        },
        author: None,
        author_hidden: !author_id_shown,
        author_id_shown,
        target: Some(summary("cast_one")),
        is_mine: false,
        media: HashMap::from([(
            first,
            vec![
                EventMediaView {
                    media_id: MediaId::parse(MEDIA[0]).unwrap(),
                    kind: MediaKind::Video,
                    url: "https://cdn.example/a.mp4".to_string(),
                    thumbnail_url: Some("https://cdn.example/a.jpg".to_string()),
                },
                EventMediaView {
                    media_id: MediaId::parse(MEDIA[1]).unwrap(),
                    kind: MediaKind::Image,
                    url: "https://cdn.example/b.png".to_string(),
                    thumbnail_url: None,
                },
            ],
        )]),
    }
}

fn expected_event(index: usize, stage: pb::ReviewStage, note: &str) -> pb::ReviewEvent {
    pb::ReviewEvent {
        id: EVENTS[index].to_string(),
        stage: stage as i32,
        outcome: "other".to_string(),
        tags: vec!["late".to_string()],
        note: note.to_string(),
        occurred_on: "2026-03-09".to_string(),
        created_at: timestamp(5),
        updated_at: timestamp(6),
        media: Vec::new(),
    }
}

#[test]
fn presents_a_review_as_ruby_review_to_proto_does() {
    let presented = ReviewPresenter::review(&view(true, Some(4)));

    assert_eq!(
        presented,
        pb::Review {
            id: REVIEW.to_string(),
            author_profile_id: GUEST.profile.to_string(),
            target_profile_id: CAST.profile.to_string(),
            is_mine: false,
            rating: 4,
            events: vec![
                pb::ReviewEvent {
                    media: vec![
                        pb::ReviewEventMedia {
                            media_id: MEDIA[0].to_string(),
                            media_type: "video".to_string(),
                            url: "https://cdn.example/a.mp4".to_string(),
                            thumbnail_url: "https://cdn.example/a.jpg".to_string(),
                        },
                        pb::ReviewEventMedia {
                            media_id: MEDIA[1].to_string(),
                            media_type: "image".to_string(),
                            url: "https://cdn.example/b.png".to_string(),
                            thumbnail_url: String::new(),
                        },
                    ],
                    ..expected_event(0, pb::ReviewStage::Reservation, "")
                },
                expected_event(1, pb::ReviewStage::Service, "Late by ten minutes"),
                expected_event(2, pb::ReviewStage::Aftercare, ""),
            ],
            created_at: timestamp(1),
            updated_at: timestamp(2),
            last_activity_at: timestamp(3),
            author: None,
            target: Some(profile_pb::ProfileSummary {
                profile_id: CAST.profile.to_string(),
                username: "cast_one".to_string(),
                display_name: "Cast".to_string(),
                avatar_url: String::new(),
                is_private: false,
                role: 2,
                industry: String::new(),
            }),
            author_hidden: false,
        }
    );
}

#[test]
fn leaves_the_author_id_empty_when_it_is_not_shown_and_an_unrated_review_at_zero() {
    let presented = ReviewPresenter::review(&view(false, None));

    assert_eq!(presented.author_profile_id, "");
    assert!(presented.author_hidden);
    assert_eq!(presented.rating, 0);
}

#[test]
fn presents_the_next_cursor_or_an_empty_one() {
    let page = |next_cursor: Option<Cursor>| Page {
        items: vec![view(true, None)],
        next_cursor,
        has_more: true,
    };

    let continued = page(Some(Cursor::new("cursor-1".to_string())));
    let last = page(None);

    assert_eq!(ReviewPresenter::next_cursor(&continued), "cursor-1");
    assert_eq!(ReviewPresenter::next_cursor(&last), "");
    let ids: Vec<String> = ReviewPresenter::reviews(&continued)
        .into_iter()
        .map(|review| review.id)
        .collect();
    assert_eq!(ids, [REVIEW]);
}
