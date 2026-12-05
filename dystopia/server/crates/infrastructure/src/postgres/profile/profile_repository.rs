use application::profile::ports::{ProfileRecord, ProfileRepository, VisibleProfileRecord};
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};
use domain::media::values::MediaId;
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

use super::sql::visible_profiles;

#[derive(sqlx::FromRow)]
struct ProfileRow {
    id: Uuid,
    username: Option<String>,
    display_name: Option<String>,
    avatar_media_id: Option<Uuid>,
    is_private: bool,
    role_code: i32,
    industry: Option<String>,
}

#[derive(sqlx::FromRow)]
struct VisibleProfileRow {
    id: Uuid,
    account_id: Uuid,
    username: Option<String>,
    display_name: Option<String>,
}

impl From<VisibleProfileRow> for VisibleProfileRecord {
    fn from(row: VisibleProfileRow) -> VisibleProfileRecord {
        VisibleProfileRecord {
            id: ProfileId::new(row.id),
            account: AccountId::new(row.account_id),
            username: row.username,
            display_name: row.display_name,
        }
    }
}

impl From<ProfileRow> for ProfileRecord {
    fn from(row: ProfileRow) -> ProfileRecord {
        ProfileRecord {
            id: ProfileId::new(row.id),
            username: row.username,
            display_name: row.display_name,
            avatar_media_id: row.avatar_media_id.map(MediaId::new),
            is_private: row.is_private,
            role_code: row.role_code,
            industry: row.industry,
        }
    }
}

const VISIBLE_IDS: &str = concat!("SELECT id ", visible_profiles!(), " AND id = ANY($1)");

const VISIBLE_ROLE_OF: &str = concat!(
    "SELECT (SELECT role FROM identity.accounts WHERE id = profiles.account_id) ",
    visible_profiles!(),
    " AND id = $1"
);

// Disabled profiles and deactivated accounts are read too, so the visibility rule is left out.
const ACCOUNT_OF: &str = "SELECT account_id FROM profile.profiles WHERE id = $1";

const VISIBLE_LOCKED_IDS: &str = concat!(
    "SELECT id ",
    visible_profiles!(),
    " AND id = ANY($1) AND is_private"
);

const VISIBLE_RECORDS: &str = concat!(
    "SELECT id, username, display_name, avatar_media_id, is_private, ",
    "(SELECT role FROM identity.accounts WHERE id = profiles.account_id) AS role_code, ",
    "(SELECT industry FROM profile.casts WHERE profile_id = profiles.id) AS industry ",
    visible_profiles!(),
    " AND id = ANY($1)"
);

const VISIBLE_PROFILE: &str = concat!(
    "SELECT id, account_id, username, display_name ",
    visible_profiles!(),
    " AND id = $1"
);

const VISIBLE_IDS_OF_ACCOUNT: &str =
    concat!("SELECT id ", visible_profiles!(), " AND account_id = $1");

fn uuids(ids: &[ProfileId]) -> Vec<Uuid> {
    ids.iter().map(ProfileId::as_uuid).collect()
}

pub struct PgProfileRepository {
    pool: PgPool,
}

impl PgProfileRepository {
    pub fn new(pool: PgPool) -> PgProfileRepository {
        PgProfileRepository { pool }
    }

    async fn profile_ids(
        &self,
        sql: &'static str,
        ids: &[ProfileId],
    ) -> Result<Vec<ProfileId>, PortError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(sql)
            .bind(uuids(ids))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(ProfileId::new).collect())
    }
}

#[async_trait]
impl ProfileRepository for PgProfileRepository {
    async fn visible_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError> {
        self.profile_ids(VISIBLE_IDS, ids).await
    }

    async fn visible_role_of(&self, profile: ProfileId) -> Result<Option<Role>, PortError> {
        let code: Option<i32> = sqlx::query_scalar(VISIBLE_ROLE_OF)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(code.map(Role::from_code))
    }

    async fn account_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError> {
        let account: Option<Uuid> = sqlx::query_scalar(ACCOUNT_OF)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(account.map(AccountId::new))
    }

    async fn visible_locked_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError> {
        self.profile_ids(VISIBLE_LOCKED_IDS, ids).await
    }

    async fn visible_records(&self, ids: &[ProfileId]) -> Result<Vec<ProfileRecord>, PortError> {
        let rows: Vec<ProfileRow> = sqlx::query_as(VISIBLE_RECORDS)
            .bind(uuids(ids))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(ProfileRecord::from).collect())
    }

    async fn visible_profile(
        &self,
        profile: ProfileId,
    ) -> Result<Option<VisibleProfileRecord>, PortError> {
        let row: Option<VisibleProfileRow> = sqlx::query_as(VISIBLE_PROFILE)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.map(VisibleProfileRecord::from))
    }

    async fn visible_ids_of_account(
        &self,
        account: AccountId,
    ) -> Result<Vec<ProfileId>, PortError> {
        let rows: Vec<Uuid> = sqlx::query_scalar(VISIBLE_IDS_OF_ACCOUNT)
            .bind(account.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(ProfileId::new).collect())
    }
}
