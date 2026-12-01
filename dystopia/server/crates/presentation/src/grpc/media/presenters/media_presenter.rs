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

    pub fn media_type_of(kind: MediaKind) -> pb::MediaType {
        match kind {
            MediaKind::Image => pb::MediaType::Image,
            MediaKind::Video => pb::MediaType::Video,
            MediaKind::Unknown => pb::MediaType::Unspecified,
        }
    }
}
