use application::media::use_cases::{
    DeleteMedia, DeleteMediaError, GetUploadUrl, GetUploadUrlError, RegisterMedia,
    RegisterMediaError, RegisterMediaInput,
};
use async_trait::async_trait;
use domain::media::values::MediaKind;
use tonic::{Request, Response, Status};

use crate::grpc::media::presenters::MediaPresenter;
use crate::grpc::shared::caller::acting_profile;
use crate::grpc::shared::status::unexpected;
use crate::grpc::stub::media::v1 as pb;
use crate::grpc::stub::media::v1::media_service_server::MediaService;

const SERVICE: &str = "media.v1.media_service";

pub struct MediaHandler {
    get_upload_url: GetUploadUrl,
    register_media: RegisterMedia,
    delete_media: DeleteMedia,
}

impl MediaHandler {
    pub fn new(
        get_upload_url: GetUploadUrl,
        register_media: RegisterMedia,
        delete_media: DeleteMedia,
    ) -> MediaHandler {
        MediaHandler {
            get_upload_url,
            register_media,
            delete_media,
        }
    }
}

#[async_trait]
impl MediaService for MediaHandler {
    async fn get_upload_url(
        &self,
        request: Request<pb::GetUploadUrlRequest>,
    ) -> Result<Response<pb::GetUploadUrlResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        match self
            .get_upload_url
            .call(&message.filename, &message.content_type, acting.profile)
            .await
        {
            Ok(issued) => Ok(Response::new(pb::GetUploadUrlResponse {
                upload_url: issued.url,
                media_key: issued.key.as_str().to_string(),
                media_id: issued.id.to_string(),
            })),
            Err(GetUploadUrlError::InvalidInput) => Err(invalid_input()),
            Err(GetUploadUrlError::Port(error)) => Err(unexpected(SERVICE, error)),
        }
    }

    async fn register_media(
        &self,
        request: Request<pb::RegisterMediaRequest>,
    ) -> Result<Response<pb::RegisterMediaResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let input = RegisterMediaInput {
            acting,
            media_id: message.media_id,
            key: message.media_key,
            kind: kind_of(message.media_type),
            filename: message.filename,
            content_type: message.content_type,
            size_bytes: message.size_bytes,
            thumbnail_key: Some(message.thumbnail_key).filter(|key| !key.is_empty()),
        };
        match self.register_media.call(input).await {
            Ok(view) => Ok(Response::new(pb::RegisterMediaResponse {
                media: Some(MediaPresenter::media(&view)),
            })),
            Err(RegisterMediaError::KeyNotIssued) => Err(invalid_input()),
            Err(RegisterMediaError::UploadMissing) => Err(Status::failed_precondition(
                "The file has not been uploaded",
            )),
            Err(RegisterMediaError::Port(error)) => Err(unexpected(SERVICE, error)),
        }
    }

    async fn delete_media(
        &self,
        request: Request<pb::DeleteMediaRequest>,
    ) -> Result<Response<pb::DeleteMediaResponse>, Status> {
        let acting = acting_profile(&request)?;
        let id = request.into_inner().id;
        let success = match self.delete_media.call(&id, acting.profile).await {
            Ok(()) => true,
            Err(
                DeleteMediaError::NotFound
                | DeleteMediaError::NotOwned
                | DeleteMediaError::FileNotDeleted,
            ) => false,
            Err(DeleteMediaError::Port(error)) => return Err(unexpected(SERVICE, error)),
        };
        Ok(Response::new(pb::DeleteMediaResponse { success }))
    }
}

fn invalid_input() -> Status {
    Status::invalid_argument("Invalid input")
}

fn kind_of(media_type: i32) -> MediaKind {
    match pb::MediaType::try_from(media_type) {
        Ok(pb::MediaType::Image) => MediaKind::Image,
        Ok(pb::MediaType::Video) => MediaKind::Video,
        // FALLBACK: Map unspecified and out-of-range values to the unknown kind.
        Ok(pb::MediaType::Unspecified) | Err(_) => MediaKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_media_types_as_kinds() {
        assert_eq!(kind_of(1), MediaKind::Image);
        assert_eq!(kind_of(2), MediaKind::Video);
        assert_eq!(kind_of(0), MediaKind::Unknown);
        assert_eq!(kind_of(99), MediaKind::Unknown);
        assert_eq!(kind_of(-1), MediaKind::Unknown);
    }
}
