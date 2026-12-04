use chrono::{DateTime, Duration, NaiveDate, Utc};
use domain::identity::values::AccountId;
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::{NewReview, Removal, Review};
use domain::review::values::{
    EventId, EventInput, EventMedia, Rating, ReviewId, ReviewRejection, Stage,
};

const ACCOUNT: &str = "0190a000-0000-7000-8000-000000000001";
const OTHER_ACCOUNT: &str = "0190a000-0000-7000-8000-000000000009";
const AUTHOR: &str = "0190a000-0000-7000-8000-000000000002";
const TARGET: &str = "0190a000-0000-7000-8000-000000000003";
const REVIEW: &str = "0190a000-0000-7000-8000-0000000000c1";
const FIRST: &str = "0190a000-0000-7000-8000-0000000000e1";
const SECOND: &str = "0190a000-0000-7000-8000-0000000000e2";
const THIRD: &str = "0190a000-0000-7000-8000-0000000000e3";
const MEDIA_A: &str = "0190a000-0000-7000-8000-0000000000a1";
const MEDIA_B: &str = "0190a000-0000-7000-8000-0000000000a2";
const MEDIA_C: &str = "0190a000-0000-7000-8000-0000000000a3";

fn event_id(value: &str) -> EventId {
    EventId::parse(value).unwrap()
}

fn media_id(value: &str) -> MediaId {
    MediaId::parse(value).unwrap()
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
}

fn at(minutes: i64) -> DateTime<Utc> {
    DateTime::<Utc>::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minutes)
}

fn input(day: u32, media: &[&str]) -> EventInput {
    EventInput {
        stage: Stage::Service,
        outcome: "satisfied".into(),
        tags: vec!["punctual".into()],
        note: None,
        occurred_on: date(day),
        media: media
            .iter()
            .map(|id| EventMedia {
                id: media_id(id),
                kind: MediaKind::Image,
            })
            .collect(),
    }
}

fn review(day: u32, media: &[&str]) -> Review {
    Review::create(
        NewReview {
            id: ReviewId::parse(REVIEW).unwrap(),
            event_id: event_id(FIRST),
            author_account: AccountId::parse(ACCOUNT).unwrap(),
            author_profile: ProfileId::parse(AUTHOR).unwrap(),
            target_profile: ProfileId::parse(TARGET).unwrap(),
            rating: Some(Rating::new(4).unwrap()),
            event: input(day, media),
        },
        at(0),
    )
}

fn event_ids(review: &Review) -> Vec<EventId> {
    review.events.iter().map(|event| event.id).collect()
}

#[test]
fn create_sets_last_occurred_on_and_activity_to_now() {
    let review = review(10, &[MEDIA_A]);

    assert_eq!(review.id, ReviewId::parse(REVIEW).unwrap());
    assert_eq!(review.author_account, AccountId::parse(ACCOUNT).unwrap());
    assert_eq!(review.author_profile, ProfileId::parse(AUTHOR).unwrap());
    assert_eq!(review.target_profile, ProfileId::parse(TARGET).unwrap());
    assert_eq!(review.rating, Some(Rating::new(4).unwrap()));
    assert_eq!(review.last_occurred_on, date(10));
    assert_eq!(review.last_activity_at, at(0));
    assert_eq!(review.created_at, at(0));
    assert_eq!(review.updated_at, at(0));
    assert_eq!(review.events.len(), 1);
    let event = &review.events[0];
    assert_eq!(event.id, event_id(FIRST));
    assert_eq!(event.stage, Stage::Service);
    assert_eq!(event.outcome, "satisfied");
    assert_eq!(event.tags, vec!["punctual".to_string()]);
    assert_eq!(event.note, None);
    assert_eq!(event.occurred_on, date(10));
    assert_eq!(event.media, input(10, &[MEDIA_A]).media);
    assert_eq!(event.created_at, at(0));
    assert_eq!(event.updated_at, at(0));
}

#[test]
fn add_event_moves_activity_and_follows_max_occurred_on() {
    let mut review = review(10, &[]);

    review.add_event(event_id(SECOND), input(8, &[]), at(5));
    assert_eq!(review.last_occurred_on, date(10));
    assert_eq!(review.last_activity_at, at(5));
    assert_eq!(review.updated_at, at(5));
    assert_eq!(review.created_at, at(0));
    let added = &review.events[0];
    assert_eq!(added.id, event_id(SECOND));
    assert_eq!(added.created_at, at(5));
    assert_eq!(added.updated_at, at(5));

    review.add_event(event_id(THIRD), input(12, &[]), at(9));
    assert_eq!(review.last_occurred_on, date(12));
    assert_eq!(review.last_activity_at, at(9));
}

#[test]
fn update_event_keeps_activity_and_returns_detached_media() {
    let mut review = review(10, &[MEDIA_A, MEDIA_B]);
    review.add_event(event_id(SECOND), input(12, &[]), at(5));

    let detached = review.update_event(event_id(FIRST), input(9, &[MEDIA_B, MEDIA_C]), at(9));

    assert_eq!(detached, vec![media_id(MEDIA_A)]);
    assert_eq!(review.last_activity_at, at(5));
    assert_eq!(review.updated_at, at(9));
    assert_eq!(review.last_occurred_on, date(12));
    let updated = review
        .events
        .iter()
        .find(|event| event.id == event_id(FIRST))
        .unwrap();
    assert_eq!(updated.occurred_on, date(9));
    assert_eq!(updated.media, input(9, &[MEDIA_B, MEDIA_C]).media);
    assert_eq!(updated.created_at, at(0));
    assert_eq!(updated.updated_at, at(9));

    review.update_event(event_id(SECOND), input(7, &[]), at(12));
    assert_eq!(review.last_occurred_on, date(9));
}

#[test]
fn remove_event_keeps_the_review_while_events_remain() {
    let mut review = review(10, &[MEDIA_A]);
    review.add_event(event_id(SECOND), input(12, &[MEDIA_B]), at(5));

    let removal = review.remove_event(event_id(SECOND), at(9));

    assert_eq!(
        removal,
        Removal::Event {
            detached: vec![media_id(MEDIA_B)]
        }
    );
    assert_eq!(event_ids(&review), vec![event_id(FIRST)]);
    assert_eq!(review.last_occurred_on, date(10));
    assert_eq!(review.last_activity_at, at(5));
    assert_eq!(review.updated_at, at(9));
}

#[test]
fn remove_last_event_removes_review_with_all_media() {
    let mut review = review(10, &[MEDIA_A, MEDIA_B]);

    let removal = review.remove_event(event_id(FIRST), at(9));

    assert_eq!(
        removal,
        Removal::Review {
            detached: vec![media_id(MEDIA_A), media_id(MEDIA_B)]
        }
    );
}

#[test]
fn unknown_event_ids_leave_the_review_unchanged() {
    let mut review = review(10, &[MEDIA_A]);
    let before = review.clone();

    assert_eq!(
        review.update_event(event_id(THIRD), input(9, &[]), at(9)),
        vec![]
    );
    assert_eq!(
        review.remove_event(event_id(THIRD), at(9)),
        Removal::Event { detached: vec![] }
    );
    assert_eq!(review.attached_media(event_id(THIRD)), vec![]);
    assert_eq!(review, before);
}

#[test]
fn events_sort_by_occurred_on_then_created_at_then_id() {
    let mut review = review(10, &[]);
    review.add_event(event_id(THIRD), input(10, &[]), at(5));
    review.add_event(event_id(SECOND), input(10, &[]), at(5));
    assert_eq!(
        event_ids(&review),
        vec![event_id(FIRST), event_id(SECOND), event_id(THIRD)]
    );

    review.update_event(event_id(FIRST), input(11, &[]), at(9));
    assert_eq!(
        event_ids(&review),
        vec![event_id(SECOND), event_id(THIRD), event_id(FIRST)]
    );
}

#[test]
fn set_rating_changes_updated_at_only() {
    let mut review = review(10, &[]);

    review.set_rating(None, at(5));
    assert_eq!(review.rating, None);
    assert_eq!(review.updated_at, at(5));
    assert_eq!(review.last_activity_at, at(0));

    review.set_rating(Some(Rating::new(2).unwrap()), at(9));
    assert_eq!(review.rating, Some(Rating::new(2).unwrap()));
    assert_eq!(review.updated_at, at(9));
}

#[test]
fn lists_media_by_review_and_by_event() {
    let mut review = review(10, &[MEDIA_B, MEDIA_A]);
    review.add_event(event_id(SECOND), input(12, &[MEDIA_C]), at(5));

    assert_eq!(
        review.media_ids(),
        vec![media_id(MEDIA_B), media_id(MEDIA_A), media_id(MEDIA_C)]
    );
    assert_eq!(
        review.attached_media(event_id(FIRST)),
        vec![media_id(MEDIA_B), media_id(MEDIA_A)]
    );
    assert_eq!(
        review.attached_media(event_id(SECOND)),
        vec![media_id(MEDIA_C)]
    );
}

#[test]
fn ensure_author_rejects_other_account() {
    let review = review(10, &[]);

    assert_eq!(
        review.ensure_author(AccountId::parse(ACCOUNT).unwrap()),
        Ok(())
    );
    assert_eq!(
        review.ensure_author(AccountId::parse(OTHER_ACCOUNT).unwrap()),
        Err(ReviewRejection::NotAuthor)
    );
}
