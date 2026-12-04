use chrono::{DateTime, NaiveDate, Utc};

use crate::review::values::{EventId, EventInput, EventMedia, Stage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEvent {
    pub id: EventId,
    pub stage: Stage,
    pub outcome: String,
    pub tags: Vec<String>,
    pub note: Option<String>,
    pub occurred_on: NaiveDate,
    pub media: Vec<EventMedia>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ReviewEvent {
    pub(crate) fn create(id: EventId, input: EventInput, now: DateTime<Utc>) -> ReviewEvent {
        ReviewEvent {
            id,
            stage: input.stage,
            outcome: input.outcome,
            tags: input.tags,
            note: input.note,
            occurred_on: input.occurred_on,
            media: input.media,
            created_at: now,
            updated_at: now,
        }
    }

    pub(crate) fn replace(&mut self, input: EventInput, now: DateTime<Utc>) {
        self.stage = input.stage;
        self.outcome = input.outcome;
        self.tags = input.tags;
        self.note = input.note;
        self.occurred_on = input.occurred_on;
        self.media = input.media;
        self.updated_at = now;
    }
}
