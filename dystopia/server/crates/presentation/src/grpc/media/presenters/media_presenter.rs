use application::media::use_cases::MediaView;
use domain::media::values::MediaKind;

use crate::grpc::shared::timestamp::iso8601_seconds;
use crate::grpc::stub::media::v1 as pb;

pub struct MediaPresenter;

impl MediaPresenter {
    pub fn media(view: &MediaView) -> pb::Media {
        let media = &view.media;
        pb::Media {
            id: media.id.to_string(),
            media_type: MediaPresenter::media_type_of(media.kind) as i32,
            url: view.url.clone(),
            thumbnail_url: view.thumbnail_url.clone(),
            // FALLBACK: Use empty values for optional columns that are NULL in the database.
            filename: media.filename.clone().unwrap_or_default(),
            content_type: media.content_type.clone().unwrap_or_default(),
            size_bytes: media.size_bytes.unwrap_or_default(),
            created_at: iso8601_seconds(media.created_at),
        }
    }

    pub fn kind_of(media_type: i32) -> MediaKind {
        match pb::MediaType::try_from(media_type) {
            Ok(pb::MediaType::Image) => MediaKind::Image,
            Ok(pb::MediaType::Video) => MediaKind::Video,
            // FALLBACK: Map unspecified and out-of-range values to the unknown kind.
            Ok(pb::MediaType::Unspecified) | Err(_) => MediaKind::Unknown,
        }
    }

    pub fn media_type_of(kind: MediaKind) -> pb::MediaType {
        match kind {
            MediaKind::Image => pb::MediaType::Image,
            MediaKind::Video => pb::MediaType::Video,
            MediaKind::Unknown => pb::MediaType::Unspecified,
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use domain::media::entities::Media;
    use domain::media::values::{MediaId, MediaKey};

    use super::*;

    const ID: &str = "0190a000-0000-7000-8000-0000000000a1";

    fn media() -> Media {
        Media {
            id: MediaId::parse(ID).unwrap(),
            kind: MediaKind::Video,
            filename: Some("clip.mp4".to_string()),
            content_type: Some("video/mp4".to_string()),
            size_bytes: Some(2048),
            key: MediaKey::stored("media/p/m.mp4".to_string()),
            thumbnail_key: MediaKey::stored("media/p/t.jpg".to_string()),
            created_at: DateTime::parse_from_rfc3339("2026-11-28T01:02:03.456Z")
                .unwrap()
                .with_timezone(&Utc),
            uploader: None,
            owner: None,
        }
    }

    fn view(media: Media) -> MediaView {
        MediaView {
            media,
            url: "https://cdn.example/m.mp4".to_string(),
            thumbnail_url: "https://cdn.example/t.jpg".to_string(),
        }
    }

    #[test]
    fn maps_media_types_both_ways() {
        assert_eq!(MediaPresenter::kind_of(1), MediaKind::Image);
        assert_eq!(MediaPresenter::kind_of(2), MediaKind::Video);
        assert_eq!(MediaPresenter::kind_of(0), MediaKind::Unknown);
        assert_eq!(MediaPresenter::kind_of(99), MediaKind::Unknown);
        assert_eq!(MediaPresenter::kind_of(-1), MediaKind::Unknown);
        assert_eq!(
            MediaPresenter::media_type_of(MediaKind::Image),
            pb::MediaType::Image
        );
        assert_eq!(
            MediaPresenter::media_type_of(MediaKind::Video),
            pb::MediaType::Video
        );
        assert_eq!(
            MediaPresenter::media_type_of(MediaKind::Unknown),
            pb::MediaType::Unspecified
        );
    }

    #[test]
    fn presents_the_view_with_the_urls_it_carries() {
        assert_eq!(
            MediaPresenter::media(&view(media())),
            pb::Media {
                id: ID.to_string(),
                media_type: pb::MediaType::Video as i32,
                url: "https://cdn.example/m.mp4".to_string(),
                thumbnail_url: "https://cdn.example/t.jpg".to_string(),
                filename: "clip.mp4".to_string(),
                content_type: "video/mp4".to_string(),
                size_bytes: 2048,
                created_at: "2026-11-28T01:02:03+00:00".to_string(),
            }
        );
    }

    #[test]
    fn presents_empty_values_for_columns_ruby_left_null() {
        let legacy = Media {
            kind: MediaKind::Unknown,
            filename: None,
            content_type: None,
            size_bytes: None,
            ..media()
        };

        let presented = MediaPresenter::media(&view(legacy));

        assert_eq!(presented.media_type, pb::MediaType::Unspecified as i32);
        assert_eq!(presented.filename, "");
        assert_eq!(presented.content_type, "");
        assert_eq!(presented.size_bytes, 0);
    }
}
