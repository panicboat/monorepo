mod footprints;
mod identity;
mod media;
mod messaging;
mod notifications;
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
    let notifications = notifications::use_cases(vars, pool, &profile)?;
    let messaging = messaging::use_cases(pool, &profile, &social, &notifications);
    let footprints = footprints::use_cases(pool, &profile, &social, &notifications);
    let mut server = GrpcServer::new(profile.resolve_caller.clone());
    server.add(media::service(media));
    server.add(review::service(review));
    server.add(notifications::service(notifications));
    server.add(messaging::service(messaging));
    server.add(footprints::service(footprints));
    Ok(server)
}
