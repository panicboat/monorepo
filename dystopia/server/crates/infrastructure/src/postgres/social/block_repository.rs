use application::shared::PortError;
use application::social::ports::BlockRepository;
use async_trait::async_trait;
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

const BLOCKED_EITHER_WAY: &str = concat!(
    "SELECT blocked_profile_id FROM social.blocks WHERE blocker_profile_id = $1 ",
    "UNION SELECT blocker_profile_id FROM social.blocks WHERE blocked_profile_id = $1"
);

pub struct PgBlockRepository {
    pool: PgPool,
}

impl PgBlockRepository {
    pub fn new(pool: PgPool) -> PgBlockRepository {
        PgBlockRepository { pool }
    }
}

#[async_trait]
impl BlockRepository for PgBlockRepository {
    async fn blocked_either_way(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(BLOCKED_EITHER_WAY)
            .bind(profile.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(ProfileId::new).collect())
    }
}
