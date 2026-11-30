pub mod media;
pub mod profile;

use std::sync::Arc;

use sqlx::PgPool;

use crate::grpc::server::GrpcServer;
use crate::slices::profile::visibility::ProfileVisibility;
use crate::vars::{VarError, Vars};

pub async fn server(vars: &Vars, pool: &PgPool) -> Result<GrpcServer, VarError> {
    let mut server = GrpcServer::new(Arc::new(ProfileVisibility::new(pool.clone())));
    server.add(media::service(vars, pool).await?);
    Ok(server)
}
