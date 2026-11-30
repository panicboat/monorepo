pub mod handler;
pub mod key;
pub mod presenter;
pub mod repository;
pub mod storage;
pub mod use_cases;

use std::sync::Arc;

use sqlx::PgPool;

use crate::grpc::rpc::Rpc;
use crate::slices::media::handler::MediaHandler;
use crate::slices::media::repository::MediaRepository;
use crate::slices::media::storage::config::StorageConfig;
use crate::stub::media::v1::media_service_server::MediaServiceServer;
use crate::vars::{VarError, Vars};

pub async fn service(
    vars: &Vars,
    rpc: Arc<Rpc>,
    pool: PgPool,
) -> Result<MediaServiceServer<MediaHandler>, VarError> {
    let storage = StorageConfig::from_vars(vars)?.build().await;
    let handler = MediaHandler::new(rpc, MediaRepository::new(pool), storage);
    Ok(MediaServiceServer::new(handler))
}
