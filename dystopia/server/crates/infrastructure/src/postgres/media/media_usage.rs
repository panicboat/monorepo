use application::media::ports::MediaUsage;
use application::shared::PortError;
use async_trait::async_trait;
use domain::media::values::MediaId;
use sqlx::PgPool;
use uuid::Uuid;

use super::media_repository::uuids;

// A table that references media is added here and to Ruby's DiscardDetachedMedia together.
const IN_USE: &str = concat!(
    "SELECT media_id FROM post.post_media WHERE media_id = ANY($1) ",
    "UNION SELECT media_id FROM post.comment_media WHERE media_id = ANY($1) ",
    "UNION SELECT avatar_media_id FROM profile.profiles WHERE avatar_media_id = ANY($1) ",
    "UNION SELECT cover_media_id FROM profile.profiles WHERE cover_media_id = ANY($1) ",
    "UNION SELECT media_id FROM review.event_media WHERE media_id = ANY($1)"
);

pub struct PgMediaUsage {
    pool: PgPool,
}

impl PgMediaUsage {
    pub fn new(pool: PgPool) -> PgMediaUsage {
        PgMediaUsage { pool }
    }
}

#[async_trait]
impl MediaUsage for PgMediaUsage {
    async fn in_use(&self, ids: &[MediaId]) -> Result<Vec<MediaId>, PortError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(IN_USE)
            .bind(uuids(ids))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(MediaId::new).collect())
    }
}
