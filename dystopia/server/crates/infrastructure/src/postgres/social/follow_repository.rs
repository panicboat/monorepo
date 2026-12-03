use application::shared::PortError;
use application::social::ports::FollowRepository;
use async_trait::async_trait;
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

const APPROVED_FOLLOWEES: &str = "SELECT followee_profile_id FROM social.follows \
     WHERE follower_profile_id = $1 AND status = 'approved' AND followee_profile_id = ANY($2)";

pub struct PgFollowRepository {
    pool: PgPool,
}

impl PgFollowRepository {
    pub fn new(pool: PgPool) -> PgFollowRepository {
        PgFollowRepository { pool }
    }
}

#[async_trait]
impl FollowRepository for PgFollowRepository {
    async fn approved_followees(
        &self,
        follower: ProfileId,
        followees: &[ProfileId],
    ) -> Result<Vec<ProfileId>, PortError> {
        let followees: Vec<Uuid> = followees.iter().map(ProfileId::as_uuid).collect();
        let rows: Vec<Uuid> = sqlx::query_scalar(APPROVED_FOLLOWEES)
            .bind(follower.as_uuid())
            .bind(followees)
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(ProfileId::new).collect())
    }
}
