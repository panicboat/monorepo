use std::path::PathBuf;
use std::sync::Arc;

use application::media::ports::MediaStorage;
use application::media::use_cases::{
    DeleteMedia, DiscardDetachedMedia, GetMediaFiles, GetUploadUrl, RegisterMedia,
    SelectOwnedMediaIds,
};
use infrastructure::local::media::LocalMediaStorage;
use infrastructure::postgres::media::{PgMediaRepository, PgMediaUsage};
use infrastructure::s3::media::S3MediaStorage;
use infrastructure::system::SystemClock;
use presentation::grpc::media::handlers::MediaHandler;
use presentation::grpc::stub::media::v1::media_service_server::MediaServiceServer;
use sqlx::PgPool;

use crate::vars::{VarError, Vars};

#[derive(Debug, Clone, PartialEq, Eq)]
enum StorageConfig {
    Local {
        app_url: String,
        uploads_dir: PathBuf,
    },
    S3 {
        bucket: String,
        region: String,
    },
}

impl StorageConfig {
    fn from_vars(vars: &Vars) -> Result<StorageConfig, VarError> {
        match vars.or("MEDIA_STORAGE", "local").as_str() {
            "local" => Ok(StorageConfig::Local {
                app_url: vars.or("APP_URL", "http://localhost:3000"),
                uploads_dir: vars
                    .or("LOCAL_UPLOADS_DIR", "../monolith/public/uploads")
                    .into(),
            }),
            "s3" => Ok(StorageConfig::S3 {
                bucket: vars.required("MEDIA_BUCKET_NAME")?,
                region: vars.or("MEDIA_BUCKET_REGION", "ap-northeast-1"),
            }),
            other => Err(VarError::Invalid {
                key: "MEDIA_STORAGE",
                expected: "`local` or `s3`",
                value: other.to_string(),
            }),
        }
    }

    async fn build(self) -> Arc<dyn MediaStorage> {
        match self {
            StorageConfig::Local {
                app_url,
                uploads_dir,
            } => Arc::new(LocalMediaStorage::new(app_url, uploads_dir)),
            StorageConfig::S3 { bucket, region } => {
                Arc::new(S3MediaStorage::new(bucket, region).await)
            }
        }
    }
}

pub struct MediaUseCases {
    pub get_upload_url: GetUploadUrl,
    pub register_media: RegisterMedia,
    pub delete_media: DeleteMedia,
    pub get_media_files: Arc<GetMediaFiles>,
    pub select_owned_media_ids: Arc<SelectOwnedMediaIds>,
    pub discard_detached_media: Arc<DiscardDetachedMedia>,
}

pub async fn use_cases(vars: &Vars, pool: &PgPool) -> Result<MediaUseCases, VarError> {
    let storage = StorageConfig::from_vars(vars)?.build().await;
    let repository = Arc::new(PgMediaRepository::new(pool.clone()));
    let usage = Arc::new(PgMediaUsage::new(pool.clone()));
    let clock = Arc::new(SystemClock);
    Ok(MediaUseCases {
        get_upload_url: GetUploadUrl::new(storage.clone()),
        register_media: RegisterMedia::new(repository.clone(), storage.clone(), clock.clone()),
        delete_media: DeleteMedia::new(repository.clone(), storage.clone()),
        get_media_files: Arc::new(GetMediaFiles::new(
            repository.clone(),
            storage.clone(),
            clock,
        )),
        select_owned_media_ids: Arc::new(SelectOwnedMediaIds::new(repository.clone())),
        discard_detached_media: Arc::new(DiscardDetachedMedia::new(repository, storage, usage)),
    })
}

pub fn service(media: MediaUseCases) -> MediaServiceServer<MediaHandler> {
    MediaServiceServer::new(MediaHandler::new(
        media.get_upload_url,
        media.register_media,
        media.delete_media,
    ))
}

#[cfg(test)]
mod tests;
