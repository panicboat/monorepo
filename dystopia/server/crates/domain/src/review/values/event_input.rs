use std::collections::HashSet;
use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;

use crate::media::values::{MediaId, MediaKind};
use crate::review::values::{EventMedia, ReviewRejection, Stage};
use crate::shared::text;

const MAX_NOTE_LENGTH: usize = 500;
const MAX_MEDIA_COUNT: usize = 4;

// Rust's \d matches every Unicode digit, while Ruby's DATE_FORMAT matches only ASCII digits.
static DATE_FORMAT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[0-9]{4}-[0-9]{2}-[0-9]{2}\z").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEventInput {
    pub stage: Option<Stage>,
    pub outcome: String,
    pub tags: Vec<String>,
    pub note: String,
    pub occurred_on: String,
    pub media: Vec<RawEventMedia>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEventMedia {
    pub media_id: String,
    pub media_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventInput {
    pub stage: Stage,
    pub outcome: String,
    pub tags: Vec<String>,
    pub note: Option<String>,
    pub occurred_on: NaiveDate,
    pub media: Vec<EventMedia>,
}

impl EventInput {
    pub fn media_ids(&self) -> Vec<MediaId> {
        self.media.iter().map(|item| item.id).collect()
    }

    pub fn new(raw: RawEventInput, today: NaiveDate) -> Result<EventInput, ReviewRejection> {
        let stage = raw.stage.ok_or(ReviewRejection::UnknownStage)?;
        if !stage.outcomes().contains(&raw.outcome.as_str()) {
            return Err(ReviewRejection::UnknownOutcome);
        }

        let unique_tags: HashSet<&str> = raw.tags.iter().map(String::as_str).collect();
        if unique_tags.len() != raw.tags.len() {
            return Err(ReviewRejection::DuplicateTags);
        }
        if !unique_tags.iter().all(|tag| stage.tags().contains(tag)) {
            return Err(ReviewRejection::UnknownTag);
        }

        if raw.note.chars().count() > MAX_NOTE_LENGTH {
            return Err(ReviewRejection::NoteTooLong);
        }
        let blank_note = text::is_blank(&raw.note);
        if blank_note
            && stage
                .note_required_outcomes()
                .contains(&raw.outcome.as_str())
        {
            return Err(ReviewRejection::NoteRequired);
        }

        let occurred_on = parse_date(&raw.occurred_on)?;
        if occurred_on > today {
            return Err(ReviewRejection::FutureDate);
        }

        let media = validate_media(stage, &raw.media)?;

        Ok(EventInput {
            stage,
            outcome: raw.outcome,
            tags: raw.tags,
            note: if blank_note { None } else { Some(raw.note) },
            occurred_on,
            media,
        })
    }
}

fn parse_date(value: &str) -> Result<NaiveDate, ReviewRejection> {
    if !DATE_FORMAT.is_match(value) {
        return Err(ReviewRejection::InvalidDate);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| ReviewRejection::InvalidDate)
}

fn validate_media(
    stage: Stage,
    media: &[RawEventMedia],
) -> Result<Vec<EventMedia>, ReviewRejection> {
    if media.is_empty() {
        return Ok(Vec::new());
    }
    if stage != Stage::Service {
        return Err(ReviewRejection::MediaOnlyOnService);
    }
    if media.len() > MAX_MEDIA_COUNT {
        return Err(ReviewRejection::TooManyMedia);
    }

    let ids = media
        .iter()
        .map(|item| MediaId::parse(&item.media_id))
        .collect::<Option<Vec<MediaId>>>()
        .ok_or(ReviewRejection::InvalidMediaId)?;
    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(ReviewRejection::DuplicateMedia);
    }
    let kinds = media
        .iter()
        .map(|item| MediaKind::parse(&item.media_type))
        .collect::<Option<Vec<MediaKind>>>()
        .ok_or(ReviewRejection::UnknownMediaType)?;

    Ok(ids
        .into_iter()
        .zip(kinds)
        .map(|(id, kind)| EventMedia { id, kind })
        .collect())
}
