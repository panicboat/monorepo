use application::media::ports::{MediaRepository, NewMedia};
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::identity::values::AccountId;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct MediaRow {
    id: Uuid,
    media_type: String,
    filename: Option<String>,
    content_type: Option<String>,
    size_bytes: Option<i64>,
    media_key: Option<String>,
    thumbnail_key: Option<String>,
    created_at: DateTime<Utc>,
    uploader_profile_id: Option<Uuid>,
    owner_account_id: Option<Uuid>,
}

impl From<MediaRow> for Media {
    fn from(row: MediaRow) -> Media {
        Media {
            id: MediaId::new(row.id),
            kind: MediaKind::from_name(&row.media_type),
            filename: row.filename,
            content_type: row.content_type,
            size_bytes: row.size_bytes,
            key: row.media_key.and_then(MediaKey::stored),
            thumbnail_key: row.thumbnail_key.and_then(MediaKey::stored),
            created_at: row.created_at,
            uploader: row.uploader_profile_id.map(ProfileId::new),
            owner: row.owner_account_id.map(AccountId::new),
        }
    }
}

// sqlx 0.9 accepts only 'static SQL, so the column list is shared through concat! instead of format!.
macro_rules! columns {
    () => {
        "id, media_type, filename, content_type, size_bytes, media_key, \
         thumbnail_key, created_at, uploader_profile_id, owner_account_id"
    };
}

const FIND_BY_ID: &str = concat!("SELECT ", columns!(), " FROM media.files WHERE id = $1");

const FIND_MANY: &str = concat!(
    "SELECT ",
    columns!(),
    " FROM media.files WHERE id = ANY($1)"
);

const OWNED_IDS: &str =
    "SELECT id FROM media.files WHERE id = ANY($1) AND uploader_profile_id = $2";

const INSERT: &str = concat!(
    "INSERT INTO media.files (id, media_type, filename, content_type, size_bytes, media_key, \
     thumbnail_key, uploader_profile_id, owner_account_id) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING ",
    columns!()
);

pub(super) fn uuids(ids: &[MediaId]) -> Vec<Uuid> {
    ids.iter().map(MediaId::as_uuid).collect()
}

pub struct PgMediaRepository {
    pool: PgPool,
}

impl PgMediaRepository {
    pub fn new(pool: PgPool) -> PgMediaRepository {
        PgMediaRepository { pool }
    }
}

#[async_trait]
impl MediaRepository for PgMediaRepository {
    async fn find(&self, id: MediaId) -> Result<Option<Media>, PortError> {
        let row: Option<MediaRow> = sqlx::query_as(FIND_BY_ID)
            .bind(id.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.map(Media::from))
    }

    async fn find_many(&self, ids: &[MediaId]) -> Result<Vec<Media>, PortError> {
        let rows: Vec<MediaRow> = sqlx::query_as(FIND_MANY)
            .bind(uuids(ids))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(Media::from).collect())
    }

    async fn owned_ids(
        &self,
        uploader: ProfileId,
        ids: &[MediaId],
    ) -> Result<Vec<MediaId>, PortError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(OWNED_IDS)
            .bind(uuids(ids))
            .bind(uploader.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(MediaId::new).collect())
    }

    async fn create(&self, new: NewMedia) -> Result<Media, PortError> {
        let row: MediaRow = sqlx::query_as(INSERT)
            .bind(new.id.as_uuid())
            .bind(new.kind.name())
            .bind(&new.filename)
            .bind(&new.content_type)
            .bind(new.size_bytes)
            .bind(new.key.as_str())
            .bind(new.thumbnail_key.as_ref().map(MediaKey::as_str))
            .bind(new.uploader.as_uuid())
            .bind(new.owner.as_uuid())
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.into())
    }

    async fn delete(&self, id: MediaId) -> Result<(), PortError> {
        sqlx::query("DELETE FROM media.files WHERE id = $1")
            .bind(id.as_uuid())
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }
}
