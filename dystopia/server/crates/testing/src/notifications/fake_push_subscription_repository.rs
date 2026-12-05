use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::notifications::ports::{PushSubscription, PushSubscriptionRepository};
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use uuid::Uuid;

struct Row {
    id: Uuid,
    created_at: DateTime<Utc>,
    subscription: PushSubscription,
}

#[derive(Default)]
pub struct FakePushSubscriptionRepository {
    rows: Mutex<Vec<Row>>,
    pub erroring: AtomicBool,
}

impl FakePushSubscriptionRepository {
    pub fn new() -> FakePushSubscriptionRepository {
        FakePushSubscriptionRepository::default()
    }

    pub fn insert(&self, subscription: PushSubscription) {
        self.rows.lock().unwrap().push(Row {
            id: Uuid::now_v7(),
            created_at: DateTime::<Utc>::UNIX_EPOCH,
            subscription,
        });
    }

    fn fail_if_erroring(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

#[async_trait]
impl PushSubscriptionRepository for FakePushSubscriptionRepository {
    async fn upsert(
        &self,
        account: AccountId,
        profile: ProfileId,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        let mut rows = self.rows.lock().unwrap();
        rows.retain(|row| {
            row.subscription.endpoint != endpoint || row.subscription.account == account
        });
        for row in rows
            .iter_mut()
            .filter(|row| row.subscription.endpoint == endpoint)
        {
            row.subscription.p256dh = p256dh.to_string();
            row.subscription.auth = auth.to_string();
        }
        match rows.iter_mut().find(|row| {
            row.subscription.endpoint == endpoint && row.subscription.profile == profile
        }) {
            Some(row) => row.subscription.account = account,
            None => rows.push(Row {
                id: Uuid::now_v7(),
                created_at: now.trunc_subsecs(6),
                subscription: PushSubscription {
                    endpoint: endpoint.to_string(),
                    p256dh: p256dh.to_string(),
                    auth: auth.to_string(),
                    account,
                    profile,
                },
            }),
        }
        Ok(())
    }

    async fn list_by_profile(
        &self,
        profile: ProfileId,
    ) -> Result<Vec<PushSubscription>, PortError> {
        self.fail_if_erroring()?;
        let rows = self.rows.lock().unwrap();
        let mut owned: Vec<&Row> = rows
            .iter()
            .filter(|row| row.subscription.profile == profile)
            .collect();
        owned.sort_by_key(|row| (row.created_at, row.id));
        Ok(owned
            .into_iter()
            .map(|row| row.subscription.clone())
            .collect())
    }

    async fn profile_counts_by_endpoint(
        &self,
        profiles: &[ProfileId],
        endpoints: &[String],
    ) -> Result<HashMap<String, i64>, PortError> {
        self.fail_if_erroring()?;
        let mut counts = HashMap::new();
        for row in self.rows.lock().unwrap().iter() {
            let subscription = &row.subscription;
            if profiles.contains(&subscription.profile)
                && endpoints.contains(&subscription.endpoint)
            {
                *counts.entry(subscription.endpoint.clone()).or_insert(0) += 1;
            }
        }
        Ok(counts)
    }

    async fn subscribed(&self, profile: ProfileId, endpoint: &str) -> Result<bool, PortError> {
        self.fail_if_erroring()?;
        Ok(self.rows.lock().unwrap().iter().any(|row| {
            row.subscription.profile == profile && row.subscription.endpoint == endpoint
        }))
    }

    async fn delete_for_profile(
        &self,
        profile: ProfileId,
        endpoint: &str,
    ) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        self.rows.lock().unwrap().retain(|row| {
            row.subscription.profile != profile || row.subscription.endpoint != endpoint
        });
        Ok(())
    }

    async fn release_endpoint(&self, account: AccountId, endpoint: &str) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        self.rows.lock().unwrap().retain(|row| {
            row.subscription.endpoint != endpoint || row.subscription.account == account
        });
        Ok(())
    }

    async fn delete_by_endpoint(&self, endpoint: &str) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        self.rows
            .lock()
            .unwrap()
            .retain(|row| row.subscription.endpoint != endpoint);
        Ok(())
    }
}
