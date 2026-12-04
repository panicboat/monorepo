use std::sync::atomic::Ordering;

use application::review::use_cases::{ReviewView, UpdateReviewEventError};
use chrono::{Duration, NaiveDate};
use domain::review::values::{RawEventInput, Stage};

use crate::review::support::{
    Actor, Fixture, GUEST, LOCKED_GUEST, LOCKED_GUEST_ALT, OPEN_CAST, VIEWER, attached, attaching,
    create_by, media_id, reservation_event, service_event,
};

async fn edit(
    fx: &Fixture,
    actor: Actor,
    event_id: &str,
    event: RawEventInput,
) -> Result<ReviewView, UpdateReviewEventError> {
    fx.update_review_event()
        .call(actor.acting(), event_id, event)
        .await
}

fn assert_invalid(result: Result<ReviewView, UpdateReviewEventError>, message: &str) {
    match result {
        Err(UpdateReviewEventError::Invalid(actual)) => assert_eq!(actual, message),
        other => panic!("expected Invalid({message}), got {other:?}"),
    }
}

fn with_note(event: RawEventInput, note: &str) -> RawEventInput {
    RawEventInput {
        note: note.to_string(),
        ..event
    }
}

async fn created_with_media(fx: &Fixture, author: Actor, media: &[(u128, &str)]) -> ReviewView {
    let media: Vec<_> = media
        .iter()
        .map(|(number, kind)| (media_id(*number), *kind))
        .collect();
    create_by(fx, author, attaching(service_event(), &media)).await
}

#[tokio::test]
async fn update_event_replaces_the_event() {
    let mut fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    let added = fx
        .add_review_event()
        .call(
            GUEST.acting(),
            &created.review.id.to_string(),
            RawEventInput {
                stage: Some(Stage::Service),
                outcome: "ended_early".to_string(),
                tags: vec!["late".to_string()],
                note: "途中で帰された".to_string(),
                occurred_on: "2026-10-02".to_string(),
                media: Vec::new(),
            },
        )
        .await
        .unwrap();
    let second = added.review.events[1].id;
    fx.now += Duration::minutes(5);

    let view = edit(
        &fx,
        GUEST,
        &second.to_string(),
        RawEventInput {
            occurred_on: "2026-10-02".to_string(),
            ..service_event()
        },
    )
    .await
    .unwrap();

    let edited = view.review.events.last().unwrap();
    assert_eq!(edited.id, second);
    assert_eq!(edited.outcome, "satisfied");
    assert_eq!(edited.note, None);
    assert_eq!(edited.updated_at, fx.now);
    assert_eq!(view.review.updated_at, fx.now);
    assert_eq!(view.review.last_activity_at, added.review.last_activity_at);
    assert_eq!(fx.reviews.stored(created.review.id), Some(view.review));
}

#[tokio::test]
async fn update_event_moves_the_last_occurred_date() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;

    let view = edit(
        &fx,
        GUEST,
        &created.review.events[0].id.to_string(),
        RawEventInput {
            outcome: "inquiry_only".to_string(),
            occurred_on: "2026-10-03".to_string(),
            ..reservation_event()
        },
    )
    .await
    .unwrap();

    assert_eq!(
        view.review.last_occurred_on,
        NaiveDate::from_ymd_opt(2026, 10, 3).unwrap()
    );
}

#[tokio::test]
async fn update_event_checks_guest_before_validating() {
    let fx = Fixture::new();
    let invalid = RawEventInput {
        stage: None,
        ..service_event()
    };

    let result = edit(&fx, OPEN_CAST, "abc", invalid).await;

    assert!(matches!(
        result,
        Err(UpdateReviewEventError::Forbidden("Guest only"))
    ));
}

#[tokio::test]
async fn update_event_validates_before_finding_the_event() {
    let fx = Fixture::new();
    let invalid = RawEventInput {
        stage: None,
        ..service_event()
    };

    assert_invalid(edit(&fx, GUEST, "abc", invalid).await, "Unknown stage");
}

#[tokio::test]
async fn update_event_reports_an_unknown_event_then_the_author() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;

    for id in ["abc", "0190a000-0000-7000-8000-000000009999"] {
        assert_invalid(
            edit(&fx, GUEST, id, service_event()).await,
            "Event not found",
        );
    }
    assert!(matches!(
        edit(
            &fx,
            VIEWER,
            &created.review.events[0].id.to_string(),
            service_event()
        )
        .await,
        Err(UpdateReviewEventError::Forbidden("Not the author"))
    ));
    assert_eq!(fx.reviews.stored(created.review.id), Some(created.review));
}

#[tokio::test]
async fn update_event_checks_the_author_before_media_ownership() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.upload_media(LOCKED_GUEST, media_id(1));

    let result = edit(
        &fx,
        VIEWER,
        &created.review.events[0].id.to_string(),
        attaching(service_event(), &[(media_id(1), "image")]),
    )
    .await;

    assert!(matches!(
        result,
        Err(UpdateReviewEventError::Forbidden("Not the author"))
    ));
}

#[tokio::test]
async fn update_event_replaces_the_attachments() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    fx.upload_media(GUEST, media_id(2));
    let created = created_with_media(&fx, GUEST, &[(1, "image")]).await;
    let event = created.review.events[0].id;

    let view = edit(
        &fx,
        GUEST,
        &event.to_string(),
        attaching(service_event(), &[(media_id(2), "video")]),
    )
    .await
    .unwrap();

    assert_eq!(attached(&view, event), vec![media_id(2)]);
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().media_ids(),
        vec![media_id(2)]
    );
}

#[tokio::test]
async fn update_event_discards_detached_media_after_commit() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    fx.upload_media(GUEST, media_id(2));
    fx.upload_media(LOCKED_GUEST, media_id(3));
    let created = created_with_media(&fx, GUEST, &[(1, "image"), (2, "video")]).await;
    let event = created.review.events[0].id.to_string();

    let refused = edit(
        &fx,
        GUEST,
        &event,
        attaching(service_event(), &[(media_id(3), "image")]),
    )
    .await;
    assert!(refused.is_err());
    assert!(fx.usage.requests.lock().unwrap().is_empty());

    edit(
        &fx,
        GUEST,
        &event,
        attaching(service_event(), &[(media_id(2), "video")]),
    )
    .await
    .unwrap();

    assert_eq!(*fx.usage.requests.lock().unwrap(), vec![vec![media_id(1)]]);
    assert!(!fx.media_exists(media_id(1)));
    assert!(fx.media_exists(media_id(2)));
}

#[tokio::test]
async fn update_event_drops_the_attachments_when_the_stage_changes() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = created_with_media(&fx, GUEST, &[(1, "image")]).await;

    edit(
        &fx,
        GUEST,
        &created.review.events[0].id.to_string(),
        RawEventInput {
            stage: Some(Stage::Aftercare),
            outcome: "closed_without_issues".to_string(),
            ..service_event()
        },
    )
    .await
    .unwrap();

    assert!(
        fx.reviews
            .stored(created.review.id)
            .unwrap()
            .media_ids()
            .is_empty()
    );
    assert!(!fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn update_event_keeps_media_still_in_use() {
    let fx = Fixture::new();
    fx.upload_media(GUEST, media_id(1));
    let created = created_with_media(&fx, GUEST, &[(1, "image")]).await;
    fx.usage.mark_in_use(media_id(1));

    edit(
        &fx,
        GUEST,
        &created.review.events[0].id.to_string(),
        service_event(),
    )
    .await
    .unwrap();

    assert!(fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn update_event_refuses_foreign_media_and_keeps_the_saved_attachments() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    fx.upload_media(LOCKED_GUEST_ALT, media_id(2));
    let created = created_with_media(&fx, LOCKED_GUEST, &[(1, "image")]).await;

    let result = edit(
        &fx,
        LOCKED_GUEST,
        &created.review.events[0].id.to_string(),
        attaching(service_event(), &[(media_id(2), "image")]),
    )
    .await;

    assert_invalid(
        result,
        "Only media the acting profile uploaded can be attached",
    );
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().media_ids(),
        vec![media_id(1)]
    );
    assert!(fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn author_can_edit_from_other_profile_of_same_account() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    let created = created_with_media(&fx, LOCKED_GUEST, &[(1, "image")]).await;
    let event = created.review.events[0].id;

    let view = edit(
        &fx,
        LOCKED_GUEST_ALT,
        &event.to_string(),
        with_note(
            attaching(service_event(), &[(media_id(1), "image")]),
            "changed",
        ),
    )
    .await
    .unwrap();

    assert_eq!(view.review.events[0].note.as_deref(), Some("changed"));
    assert_eq!(attached(&view, event), vec![media_id(1)]);
    assert!(fx.media_exists(media_id(1)));
}

#[tokio::test]
async fn update_event_refuses_a_sibling_adding_media_the_event_does_not_have() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    fx.upload_media(LOCKED_GUEST, media_id(2));
    let created = created_with_media(&fx, LOCKED_GUEST, &[(1, "image")]).await;

    let result = edit(
        &fx,
        LOCKED_GUEST_ALT,
        &created.review.events[0].id.to_string(),
        attaching(
            service_event(),
            &[(media_id(1), "image"), (media_id(2), "video")],
        ),
    )
    .await;

    assert_invalid(
        result,
        "Only media the acting profile uploaded can be attached",
    );
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().media_ids(),
        vec![media_id(1)]
    );
}

#[tokio::test]
async fn update_event_refuses_a_sibling_adding_its_own_media() {
    let fx = Fixture::new();
    fx.upload_media(LOCKED_GUEST, media_id(1));
    fx.upload_media(LOCKED_GUEST_ALT, media_id(2));
    let created = created_with_media(&fx, LOCKED_GUEST, &[(1, "image")]).await;

    let result = edit(
        &fx,
        LOCKED_GUEST_ALT,
        &created.review.events[0].id.to_string(),
        attaching(
            service_event(),
            &[(media_id(1), "image"), (media_id(2), "image")],
        ),
    )
    .await;

    assert_invalid(result, "Only the writing profile can attach new media");
    assert_eq!(
        fx.reviews.stored(created.review.id).unwrap().media_ids(),
        vec![media_id(1)]
    );
}

#[tokio::test]
async fn update_event_reports_a_failed_write_as_port() {
    let fx = Fixture::new();
    let created = create_by(&fx, GUEST, reservation_event()).await;
    fx.reviews.erroring.store(true, Ordering::SeqCst);

    let result = edit(
        &fx,
        GUEST,
        &created.review.events[0].id.to_string(),
        service_event(),
    )
    .await;

    assert!(matches!(result, Err(UpdateReviewEventError::Port(_))));
}
