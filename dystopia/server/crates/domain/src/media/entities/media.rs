use chrono::{DateTime, Utc};

use crate::identity::values::AccountId;
use crate::media::values::{MediaId, MediaKey, MediaKind};
use crate::profile::values::ProfileId;

#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub id: MediaId,
    pub kind: MediaKind,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub key: Option<MediaKey>,
    pub thumbnail_key: Option<MediaKey>,
    pub created_at: DateTime<Utc>,
    pub uploader: Option<ProfileId>,
    pub owner: Option<AccountId>,
}

impl Media {
    pub fn uploaded_by(&self, profile: ProfileId) -> bool {
        self.uploader == Some(profile)
    }

    pub fn files(&self) -> Vec<&MediaKey> {
        [&self.key, &self.thumbnail_key]
            .into_iter()
            .flatten()
            .collect()
    }
}
