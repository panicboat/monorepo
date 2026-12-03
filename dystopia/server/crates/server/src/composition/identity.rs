use std::sync::Arc;

use application::identity::use_cases::GetAccountRole;
use infrastructure::postgres::identity::PgAccountRepository;
use sqlx::PgPool;

pub struct IdentityUseCases {
    pub get_account_role: Arc<GetAccountRole>,
}

pub fn use_cases(pool: &PgPool) -> IdentityUseCases {
    let accounts = Arc::new(PgAccountRepository::new(pool.clone()));
    IdentityUseCases {
        get_account_role: Arc::new(GetAccountRole::new(accounts)),
    }
}
