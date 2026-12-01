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

#[cfg(test)]
mod tests {
    use super::*;

    const UPLOADER: &str = "0190a000-0000-7000-8000-000000000001";
    const OTHER: &str = "0190a000-0000-7000-8000-000000000002";
    const MEDIA: &str = "0190a000-0000-7000-8000-0000000000a1";

    fn profile(value: &str) -> ProfileId {
        ProfileId::parse(value).unwrap()
    }

    fn key(raw: &str) -> MediaKey {
        MediaKey::stored(raw.to_string()).unwrap()
    }

    fn media() -> Media {
        Media {
            id: MediaId::parse(MEDIA).unwrap(),
            kind: MediaKind::Image,
            filename: Some("photo.png".to_string()),
            content_type: Some("image/png".to_string()),
            size_bytes: Some(10),
            key: Some(key("media/p/m.png")),
            thumbnail_key: None,
            created_at: DateTime::<Utc>::UNIX_EPOCH,
            uploader: Some(profile(UPLOADER)),
            owner: None,
        }
    }

    #[test]
    fn lists_the_files_that_exist() {
        let mut media = media();
        assert_eq!(media.files(), vec![&key("media/p/m.png")]);

        media.thumbnail_key = Some(key("media/p/t.png"));
        assert_eq!(
            media.files(),
            vec![&key("media/p/m.png"), &key("media/p/t.png")]
        );

        media.key = None;
        assert_eq!(media.files(), vec![&key("media/p/t.png")]);

        media.thumbnail_key = None;
        assert!(media.files().is_empty());
    }

    #[test]
    fn is_uploaded_only_by_its_recorded_uploader() {
        let mut media = media();
        assert!(media.uploaded_by(profile(UPLOADER)));
        assert!(!media.uploaded_by(profile(OTHER)));

        media.uploader = None;
        assert!(!media.uploaded_by(profile(UPLOADER)));
    }
}
