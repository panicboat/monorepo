use chrono::NaiveDate;
use domain::media::values::{MediaId, MediaKind};
use domain::review::values::{
    EventInput, EventMedia, RawEventInput, RawEventMedia, ReviewRejection, Stage,
};
use uuid::Uuid;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 17).unwrap()
}

fn base() -> RawEventInput {
    RawEventInput {
        stage: Some(Stage::Service),
        outcome: "satisfied".into(),
        tags: vec!["punctual".into()],
        note: String::new(),
        occurred_on: "2026-10-17".into(),
        media: vec![],
    }
}

fn raw(stage: &str, outcome: &str, occurred_on: &str) -> RawEventInput {
    RawEventInput {
        stage: Stage::parse(stage),
        outcome: outcome.into(),
        tags: vec![],
        occurred_on: occurred_on.into(),
        ..base()
    }
}

fn raw_on(occurred_on: &str) -> RawEventInput {
    RawEventInput {
        occurred_on: occurred_on.into(),
        ..base()
    }
}

fn with_note(note: String) -> RawEventInput {
    RawEventInput { note, ..base() }
}

fn required_note_outcome(note: &str) -> RawEventInput {
    RawEventInput {
        outcome: "ended_early".into(),
        note: note.into(),
        ..base()
    }
}

fn with_tags(tags: &[&str]) -> RawEventInput {
    RawEventInput {
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
        ..base()
    }
}

fn with_media(media: Vec<RawEventMedia>) -> RawEventInput {
    RawEventInput { media, ..base() }
}

fn media_of(media_type: &str) -> RawEventMedia {
    RawEventMedia {
        media_id: Uuid::now_v7().to_string(),
        media_type: media_type.into(),
    }
}

fn media(count: usize) -> Vec<RawEventMedia> {
    (0..count).map(|_| media_of("image")).collect()
}

#[test]
fn accepts_an_event_of_the_review_catalog_and_drops_a_blank_note() {
    assert_eq!(
        EventInput::new(base(), today()),
        Ok(EventInput {
            stage: Stage::Service,
            outcome: "satisfied".into(),
            tags: vec!["punctual".into()],
            note: None,
            occurred_on: today(),
            media: vec![],
        })
    );
}

#[test]
fn refuses_codes_of_another_stage_and_of_the_karte_catalog() {
    for outcome in ["booked", "completed"] {
        let input = RawEventInput {
            outcome: outcome.into(),
            ..base()
        };
        assert_eq!(
            EventInput::new(input, today()),
            Err(ReviewRejection::UnknownOutcome)
        );
    }
    assert_eq!(
        EventInput::new(with_tags(&["payment_ok"]), today()),
        Err(ReviewRejection::UnknownTag)
    );
    assert_eq!(
        EventInput::new(with_tags(&["late", "late"]), today()),
        Err(ReviewRejection::DuplicateTags)
    );
}

#[test]
fn refuses_an_unknown_stage() {
    assert_eq!(
        EventInput::new(raw("karte", "satisfied", "2026-10-17"), today()),
        Err(ReviewRejection::UnknownStage)
    );
}

#[test]
fn requires_a_note_for_the_serious_outcomes() {
    assert_eq!(
        EventInput::new(raw("reservation", "cast_no_show", "2026-10-17"), today()),
        Err(ReviewRejection::NoteRequired)
    );
    assert_eq!(
        EventInput::new(required_note_outcome("  "), today()),
        Err(ReviewRejection::NoteRequired)
    );
    assert_eq!(
        EventInput::new(raw("aftercare", "trouble_occurred", "2026-10-17"), today()),
        Err(ReviewRejection::NoteRequired)
    );
    assert_eq!(
        EventInput::new(with_note("a".repeat(501)), today()),
        Err(ReviewRejection::NoteTooLong)
    );
}

#[test]
fn treats_full_width_spaces_as_no_note() {
    assert_eq!(
        EventInput::new(with_note("\u{3000}".into()), today())
            .unwrap()
            .note,
        None
    );
    assert_eq!(
        EventInput::new(required_note_outcome("\u{3000}"), today()),
        Err(ReviewRejection::NoteRequired)
    );
}

#[test]
fn keeps_a_note_with_its_surrounding_spaces() {
    let input = EventInput::new(required_note_outcome(" left early "), today()).unwrap();

    assert_eq!(input.note.as_deref(), Some(" left early "));
}

#[test]
fn refuses_a_malformed_or_future_date() {
    assert_eq!(
        EventInput::new(raw_on("2026/10/17"), today()),
        Err(ReviewRejection::InvalidDate)
    );
    assert_eq!(
        EventInput::new(raw_on("2026-10-18"), today()),
        Err(ReviewRejection::FutureDate)
    );
}

#[test]
fn keeps_up_to_four_attachments_on_a_service_event() {
    let input = EventInput::new(with_media(media(4)), today()).unwrap();

    assert_eq!(input.media.len(), 4);
}

#[test]
fn refuses_attachments_on_other_stages() {
    let input = RawEventInput {
        media: media(1),
        ..raw("aftercare", "closed_without_issues", "2026-10-17")
    };

    assert_eq!(
        EventInput::new(input, today()),
        Err(ReviewRejection::MediaOnlyOnService)
    );
}

#[test]
fn refuses_a_fifth_attachment_a_repeated_media_and_an_unknown_type() {
    assert_eq!(
        EventInput::new(with_media(media(5)), today()),
        Err(ReviewRejection::TooManyMedia)
    );
    let one = media(1);
    assert_eq!(
        EventInput::new(with_media([one.clone(), one].concat()), today()),
        Err(ReviewRejection::DuplicateMedia)
    );
    assert_eq!(
        EventInput::new(with_media(vec![media_of("audio")]), today()),
        Err(ReviewRejection::UnknownMediaType)
    );
}

#[test]
fn refuses_a_media_type_in_another_case() {
    assert_eq!(
        EventInput::new(with_media(vec![media_of("IMAGE")]), today()),
        Err(ReviewRejection::UnknownMediaType)
    );
}

#[test]
fn refuses_a_media_id_that_is_not_a_uuid() {
    let item = RawEventMedia {
        media_id: "not-a-uuid".into(),
        media_type: "image".into(),
    };

    assert_eq!(
        EventInput::new(with_media(vec![item]), today()),
        Err(ReviewRejection::InvalidMediaId)
    );
}

#[test]
fn returns_no_attachments_when_none_are_given() {
    assert_eq!(EventInput::new(base(), today()).unwrap().media, vec![]);
}

#[test]
fn keeps_the_media_id_and_kind_in_order() {
    let video = media_of("video");
    let image = media_of("image");
    let expected = vec![
        EventMedia {
            id: MediaId::parse(&video.media_id).unwrap(),
            kind: MediaKind::Video,
        },
        EventMedia {
            id: MediaId::parse(&image.media_id).unwrap(),
            kind: MediaKind::Image,
        },
    ];

    let input = EventInput::new(with_media(vec![video, image]), today()).unwrap();

    assert_eq!(input.media, expected);
}

#[test]
fn lists_the_media_ids_in_order() {
    let video = media_of("video");
    let image = media_of("image");
    let expected = vec![
        MediaId::parse(&video.media_id).unwrap(),
        MediaId::parse(&image.media_id).unwrap(),
    ];

    let input = EventInput::new(with_media(vec![video, image]), today()).unwrap();

    assert_eq!(input.media_ids(), expected);
}

#[test]
fn checks_run_in_ruby_order() {
    // Unknown outcome and a future date: the outcome is reported first.
    assert_eq!(
        EventInput::new(raw("service", "bogus", "2999-01-01"), today()),
        Err(ReviewRejection::UnknownOutcome)
    );
    let malformed_date_with_media = RawEventInput {
        media: media(5),
        ..raw_on("bogus")
    };
    assert_eq!(
        EventInput::new(malformed_date_with_media, today()),
        Err(ReviewRejection::InvalidDate)
    );
    let too_many_on_aftercare = RawEventInput {
        media: media(5),
        ..raw("aftercare", "closed_without_issues", "2026-10-17")
    };
    assert_eq!(
        EventInput::new(too_many_on_aftercare, today()),
        Err(ReviewRejection::MediaOnlyOnService)
    );
}

#[test]
fn note_length_counts_characters() {
    assert!(EventInput::new(with_note("あ".repeat(500)), today()).is_ok());
    assert_eq!(
        EventInput::new(with_note("あ".repeat(501)), today()),
        Err(ReviewRejection::NoteTooLong)
    );
}

#[test]
fn note_of_ideographic_spaces_is_blank() {
    let input = EventInput::new(with_note("\u{3000}\t\n".into()), today()).unwrap();
    assert_eq!(input.note, None);
    assert_eq!(
        EventInput::new(required_note_outcome("\u{3000}"), today()),
        Err(ReviewRejection::NoteRequired)
    );
}

#[test]
fn occurred_on_today_in_japan_is_accepted_before_utc_midnight() {
    // today is computed by the caller in +09:00; 2026-12-04 in Japan while UTC is still 2026-12-03.
    assert!(
        EventInput::new(
            raw_on("2026-12-04"),
            NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
        )
        .is_ok()
    );
}

#[test]
fn rejects_impossible_and_non_padded_dates() {
    for date in ["2026-02-30", "2026-2-03", "２０２６-01-01"] {
        assert_eq!(
            EventInput::new(raw_on(date), today()),
            Err(ReviewRejection::InvalidDate)
        );
    }
}
