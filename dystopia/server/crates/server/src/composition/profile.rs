use std::sync::Arc;

use application::profile::use_cases::ResolveCaller;
use infrastructure::postgres::profile::PgCallerProfiles;
use sqlx::PgPool;

pub fn resolve_caller(pool: &PgPool) -> Arc<ResolveCaller> {
    let profiles = Arc::new(PgCallerProfiles::new(pool.clone()));
    Arc::new(ResolveCaller::new(profiles))
}
