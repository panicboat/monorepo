mod identity;
mod media;
mod profile;
mod review;
mod social;

use presentation::grpc::shared::GrpcServer;
use sqlx::PgPool;

use crate::vars::{VarError, Vars};

pub async fn server(vars: &Vars, pool: &PgPool) -> Result<GrpcServer, VarError> {
    let identity = identity::use_cases(pool);
    let media = media::use_cases(vars, pool).await?;
    let profile = profile::use_cases(pool, &media);
    let social = social::use_cases(pool, &profile);
    let review = review::use_cases(pool, &identity, &media, &profile, &social);
    let mut server = GrpcServer::new(profile.resolve_caller.clone());
    server.add(media::service(media));
    server.add(review::service(review));
    Ok(server)
}
