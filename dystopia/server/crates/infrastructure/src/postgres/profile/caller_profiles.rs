use application::profile::ports::CallerProfiles;
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

// Both lookups share one visibility rule, and sqlx 0.9 accepts only 'static SQL, so it is spliced with concat!.
macro_rules! visible_profiles {
    () => {
        "FROM profile.profiles WHERE disabled_at IS NULL \
         AND account_id IN (SELECT id FROM identity.accounts WHERE deactivated_at IS NULL)"
    };
}

const VISIBLE_IDS_BY_ACCOUNT: &str = concat!(
    "SELECT id ",
    visible_profiles!(),
    " AND account_id = $1 LIMIT 2"
);

const VISIBLE_ACCOUNT_BY_ID: &str =
    concat!("SELECT account_id ", visible_profiles!(), " AND id = $1");

pub struct PgCallerProfiles {
    pool: PgPool,
}

impl PgCallerProfiles {
    pub fn new(pool: PgPool) -> PgCallerProfiles {
        PgCallerProfiles { pool }
    }
}

#[async_trait]
impl CallerProfiles for PgCallerProfiles {
    async fn only_visible_of(&self, account: AccountId) -> Result<Option<ProfileId>, PortError> {
        let rows: Vec<(Uuid,)> = sqlx::query_as(VISIBLE_IDS_BY_ACCOUNT)
            .bind(account.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        // An account with several profiles gets none, so a missing header never acts as an unintended profile.
        Ok(match rows.as_slice() {
            [(profile_id,)] => Some(ProfileId::new(*profile_id)),
            _ => None,
        })
    }

    async fn visible_owner_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError> {
        let owner: Option<(Uuid,)> = sqlx::query_as(VISIBLE_ACCOUNT_BY_ID)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(owner.map(|(account_id,)| AccountId::new(account_id)))
    }
}
