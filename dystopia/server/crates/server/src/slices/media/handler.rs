use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use tonic::{Request, Response, Status};

use crate::grpc::caller::acting_profile;
use crate::grpc::status::unexpected;
use crate::slices::media::presenter::{media_type_name, to_proto};
use crate::slices::media::repository::MediaRepository;
use crate::slices::media::storage::Storage;
use crate::slices::media::use_cases::delete_media::{DeleteMedia, DeleteMediaError};
use crate::slices::media::use_cases::get_upload_url::{GetUploadUrl, GetUploadUrlError};
use crate::slices::media::use_cases::register_media::{
    RegisterMedia, RegisterMediaError, RegisterMediaInput,
};
use crate::stub::media::v1 as pb;
use crate::stub::media::v1::media_service_server::MediaService;

const SERVICE: &str = "media.v1.media_service";

pub struct MediaHandler {
    storage: Arc<dyn Storage>,
    get_upload_url: GetUploadUrl,
    register_media: RegisterMedia,
    delete_media: DeleteMedia,
}

impl MediaHandler {
    pub fn new(repo: MediaRepository, storage: Arc<dyn Storage>) -> MediaHandler {
        MediaHandler {
            get_upload_url: GetUploadUrl::new(storage.clone()),
            register_media: RegisterMedia::new(repo.clone(), storage.clone()),
            delete_media: DeleteMedia::new(repo, storage.clone()),
            storage,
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
            .call(&message.filename, &message.content_type, acting.profile_id)
            .await
        {
            Ok(target) => Ok(Response::new(pb::GetUploadUrlResponse {
                upload_url: target.upload_url,
                media_key: target.media_key,
                media_id: target.media_id.to_string(),
            })),
            Err(GetUploadUrlError::InvalidInput) => Err(invalid_input()),
            Err(GetUploadUrlError::Storage(error)) => Err(unexpected(SERVICE, error)),
        }
    }

    async fn register_media(
        &self,
        request: Request<pb::RegisterMediaRequest>,
    ) -> Result<Response<pb::RegisterMediaResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let input = RegisterMediaInput {
            profile_id: acting.profile_id,
            account_id: acting.account_id,
            media_id: message.media_id,
            media_key: message.media_key,
            media_type: media_type_name(message.media_type).to_string(),
            filename: message.filename,
            content_type: message.content_type,
            size_bytes: message.size_bytes,
            thumbnail_key: Some(message.thumbnail_key).filter(|key| !key.is_empty()),
        };
        let row = match self.register_media.call(input).await {
            Ok(row) => row,
            Err(RegisterMediaError::KeyNotIssued) => return Err(invalid_input()),
            Err(RegisterMediaError::UploadMissing) => {
                return Err(Status::failed_precondition(
                    "The file has not been uploaded",
                ));
            }
            Err(RegisterMediaError::InvalidOwner(error)) => return Err(unexpected(SERVICE, error)),
            Err(RegisterMediaError::Storage(error)) => return Err(unexpected(SERVICE, error)),
            Err(RegisterMediaError::Database(error)) => return Err(unexpected(SERVICE, error)),
        };
        let media = to_proto(&row, self.storage.as_ref(), SystemTime::now())
            .await
            .map_err(|error| unexpected(SERVICE, error))?;
        Ok(Response::new(pb::RegisterMediaResponse {
            media: Some(media),
        }))
    }

    async fn delete_media(
        &self,
        request: Request<pb::DeleteMediaRequest>,
    ) -> Result<Response<pb::DeleteMediaResponse>, Status> {
        let acting = acting_profile(&request)?;
        let id = request.into_inner().id;
        let success = match self.delete_media.call(&id, acting.profile_id).await {
            Ok(()) => true,
            Err(
                DeleteMediaError::NotFound
                | DeleteMediaError::NotOwned
                | DeleteMediaError::FileNotDeleted,
            ) => false,
            Err(DeleteMediaError::Storage(error)) => return Err(unexpected(SERVICE, error)),
            Err(DeleteMediaError::Database(error)) => return Err(unexpected(SERVICE, error)),
        };
        Ok(Response::new(pb::DeleteMediaResponse { success }))
    }
}

fn invalid_input() -> Status {
    Status::invalid_argument("Invalid input")
}
