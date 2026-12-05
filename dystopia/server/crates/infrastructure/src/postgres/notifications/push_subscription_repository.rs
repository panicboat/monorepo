use std::collections::HashMap;

use application::notifications::ports::{PushSubscription, PushSubscriptionRepository};
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct SubscriptionRow {
    endpoint: String,
    p256dh: String,
    auth: String,
    account_id: Uuid,
    profile_id: Uuid,
}

const RELEASE_OTHER_ACCOUNTS: &str =
    "DELETE FROM notifications.push_subscriptions WHERE account_id <> $1 AND endpoint = $2";

const ALIGN_KEYS: &str = "UPDATE notifications.push_subscriptions \
     SET p256dh = $2, auth = $3, updated_at = $4 WHERE endpoint = $1";

const INSERT: &str = "INSERT INTO notifications.push_subscriptions \
     (id, account_id, profile_id, endpoint, p256dh, auth, created_at, updated_at) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $7) \
     ON CONFLICT (endpoint, profile_id) DO UPDATE SET account_id = EXCLUDED.account_id, \
     p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth, updated_at = EXCLUDED.updated_at";

const LIST_BY_PROFILE: &str = "SELECT endpoint, p256dh, auth, account_id, profile_id \
     FROM notifications.push_subscriptions WHERE profile_id = $1 ORDER BY created_at, id";

const PROFILE_COUNTS_BY_ENDPOINT: &str = "SELECT endpoint, count(*) \
     FROM notifications.push_subscriptions \
     WHERE profile_id = ANY($1) AND endpoint = ANY($2) GROUP BY endpoint";

const SUBSCRIBED: &str = "SELECT EXISTS (SELECT 1 FROM notifications.push_subscriptions \
     WHERE profile_id = $1 AND endpoint = $2)";

const DELETE_FOR_PROFILE: &str =
    "DELETE FROM notifications.push_subscriptions WHERE profile_id = $1 AND endpoint = $2";

const DELETE_BY_ENDPOINT: &str = "DELETE FROM notifications.push_subscriptions WHERE endpoint = $1";

impl From<SubscriptionRow> for PushSubscription {
    fn from(row: SubscriptionRow) -> PushSubscription {
        PushSubscription {
            endpoint: row.endpoint,
            p256dh: row.p256dh,
            auth: row.auth,
            account: AccountId::new(row.account_id),
            profile: ProfileId::new(row.profile_id),
        }
    }
}

pub struct PgPushSubscriptionRepository {
    pool: PgPool,
}

impl PgPushSubscriptionRepository {
    pub fn new(pool: PgPool) -> PgPushSubscriptionRepository {
        PgPushSubscriptionRepository { pool }
    }
}

#[async_trait]
impl PushSubscriptionRepository for PgPushSubscriptionRepository {
    async fn upsert(
        &self,
        account: AccountId,
        profile: ProfileId,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let mut transaction = self.pool.begin().await.map_err(PortError::new)?;
        sqlx::query(RELEASE_OTHER_ACCOUNTS)
            .bind(account.as_uuid())
            .bind(endpoint)
            .execute(&mut *transaction)
            .await
            .map_err(PortError::new)?;
        sqlx::query(ALIGN_KEYS)
            .bind(endpoint)
            .bind(p256dh)
            .bind(auth)
            .bind(now)
            .execute(&mut *transaction)
            .await
            .map_err(PortError::new)?;
        sqlx::query(INSERT)
            .bind(Uuid::now_v7())
            .bind(account.as_uuid())
            .bind(profile.as_uuid())
            .bind(endpoint)
            .bind(p256dh)
            .bind(auth)
            .bind(now)
            .execute(&mut *transaction)
            .await
            .map_err(PortError::new)?;
        transaction.commit().await.map_err(PortError::new)
    }

    async fn list_by_profile(
        &self,
        profile: ProfileId,
    ) -> Result<Vec<PushSubscription>, PortError> {
        let rows: Vec<SubscriptionRow> = sqlx::query_as(LIST_BY_PROFILE)
            .bind(profile.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().map(PushSubscription::from).collect())
    }

    async fn profile_counts_by_endpoint(
        &self,
        profiles: &[ProfileId],
        endpoints: &[String],
    ) -> Result<HashMap<String, i64>, PortError> {
        if profiles.is_empty() || endpoints.is_empty() {
            return Ok(HashMap::new());
        }
        let profiles: Vec<Uuid> = profiles.iter().map(ProfileId::as_uuid).collect();
        let rows: Vec<(String, i64)> = sqlx::query_as(PROFILE_COUNTS_BY_ENDPOINT)
            .bind(profiles)
            .bind(endpoints)
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows.into_iter().collect())
    }

    async fn subscribed(&self, profile: ProfileId, endpoint: &str) -> Result<bool, PortError> {
        sqlx::query_scalar(SUBSCRIBED)
            .bind(profile.as_uuid())
            .bind(endpoint)
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)
    }

    async fn delete_for_profile(
        &self,
        profile: ProfileId,
        endpoint: &str,
    ) -> Result<(), PortError> {
        sqlx::query(DELETE_FOR_PROFILE)
            .bind(profile.as_uuid())
            .bind(endpoint)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }

    async fn release_endpoint(&self, account: AccountId, endpoint: &str) -> Result<(), PortError> {
        sqlx::query(RELEASE_OTHER_ACCOUNTS)
            .bind(account.as_uuid())
            .bind(endpoint)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }

    async fn delete_by_endpoint(&self, endpoint: &str) -> Result<(), PortError> {
        sqlx::query(DELETE_BY_ENDPOINT)
            .bind(endpoint)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }
}
