use std::path::PathBuf;
use std::sync::Arc;

use application::media::ports::MediaStorage;
use application::media::use_cases::{DeleteMedia, GetUploadUrl, RegisterMedia};
use infrastructure::local::media::LocalMediaStorage;
use infrastructure::postgres::media::PgMediaRepository;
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

pub async fn service(
    vars: &Vars,
    pool: &PgPool,
) -> Result<MediaServiceServer<MediaHandler>, VarError> {
    let storage = StorageConfig::from_vars(vars)?.build().await;
    let repository = Arc::new(PgMediaRepository::new(pool.clone()));
    let handler = MediaHandler::new(
        GetUploadUrl::new(storage.clone()),
        RegisterMedia::new(repository.clone(), storage.clone(), Arc::new(SystemClock)),
        DeleteMedia::new(repository, storage),
    );
    Ok(MediaServiceServer::new(handler))
}

#[cfg(test)]
mod tests;
