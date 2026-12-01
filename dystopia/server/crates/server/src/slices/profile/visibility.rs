use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::grpc::caller::{LookupError, ProfileLookup};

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

pub struct ProfileVisibility {
    pool: PgPool,
}

impl ProfileVisibility {
    pub fn new(pool: PgPool) -> ProfileVisibility {
        ProfileVisibility { pool }
    }
}

#[async_trait]
impl ProfileLookup for ProfileVisibility {
    async fn only_visible_id_of(&self, account_id: Uuid) -> Result<Option<Uuid>, LookupError> {
        let rows: Vec<(Uuid,)> = sqlx::query_as(VISIBLE_IDS_BY_ACCOUNT)
            .bind(account_id)
            .fetch_all(&self.pool)
            .await?;
        // An account with several profiles gets none, so a missing header never acts as an unintended profile.
        Ok(match rows.as_slice() {
            [(profile_id,)] => Some(*profile_id),
            _ => None,
        })
    }

    async fn visible_owner_of(&self, profile_id: Uuid) -> Result<Option<Uuid>, LookupError> {
        let owner: Option<(Uuid,)> = sqlx::query_as(VISIBLE_ACCOUNT_BY_ID)
            .bind(profile_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(owner.map(|(account_id,)| account_id))
    }
}
