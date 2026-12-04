use application::identity::ports::AccountRepository;
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};
use sqlx::PgPool;

const ROLE_OF: &str = "SELECT role FROM identity.accounts WHERE id = $1";

pub struct PgAccountRepository {
    pool: PgPool,
}

impl PgAccountRepository {
    pub fn new(pool: PgPool) -> PgAccountRepository {
        PgAccountRepository { pool }
    }
}

#[async_trait]
impl AccountRepository for PgAccountRepository {
    async fn role_of(&self, account: AccountId) -> Result<Option<Role>, PortError> {
        let code: Option<i32> = sqlx::query_scalar(ROLE_OF)
            .bind(account.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(code.map(Role::from_code))
    }
}
