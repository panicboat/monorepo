mod media;
mod profile;

use presentation::grpc::shared::GrpcServer;
use sqlx::PgPool;

use crate::vars::{VarError, Vars};

pub async fn server(vars: &Vars, pool: &PgPool) -> Result<GrpcServer, VarError> {
    let mut server = GrpcServer::new(profile::resolve_caller(pool));
    server.add(media::service(vars, pool).await?);
    Ok(server)
}
