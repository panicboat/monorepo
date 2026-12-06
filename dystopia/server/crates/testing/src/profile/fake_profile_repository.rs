use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::profile::ports::{ProfileRecord, ProfileRepository, VisibleProfileRecord};
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};
use domain::profile::values::ProfileId;

struct Row {
    account: AccountId,
    record: ProfileRecord,
    visible: bool,
}

#[derive(Default)]
pub struct FakeProfileRepository {
    rows: Mutex<Vec<Row>>,
    pub erroring: AtomicBool,
}

impl FakeProfileRepository {
    pub fn new() -> FakeProfileRepository {
        FakeProfileRepository::default()
    }

    pub fn add(&self, account: AccountId, record: ProfileRecord) {
        self.rows.lock().unwrap().push(Row {
            account,
            record,
            visible: true,
        });
    }

    pub fn hide_profile(&self, profile: ProfileId) {
        for row in self.rows.lock().unwrap().iter_mut() {
            if row.record.id == profile {
                row.visible = false;
            }
        }
    }

    fn check_connection(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }

    fn visible_records_of(
        &self,
        ids: &[ProfileId],
        keep: impl Fn(&ProfileRecord) -> bool,
    ) -> Result<Vec<ProfileRecord>, PortError> {
        self.check_connection()?;
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|row| row.visible && ids.contains(&row.record.id) && keep(&row.record))
            .map(|row| row.record.clone())
            .collect())
    }
}

#[async_trait]
impl ProfileRepository for FakeProfileRepository {
    async fn visible_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError> {
        Ok(self
            .visible_records_of(ids, |_| true)?
            .into_iter()
            .map(|record| record.id)
            .collect())
    }

    async fn visible_role_of(&self, profile: ProfileId) -> Result<Option<Role>, PortError> {
        Ok(self
            .visible_records_of(&[profile], |_| true)?
            .first()
            .map(|record| Role::from_code(record.role_code)))
    }

    async fn account_of(&self, profile: ProfileId) -> Result<Option<AccountId>, PortError> {
        self.check_connection()?;
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|row| row.record.id == profile)
            .map(|row| row.account))
    }

    async fn visible_locked_ids(&self, ids: &[ProfileId]) -> Result<Vec<ProfileId>, PortError> {
        Ok(self
            .visible_records_of(ids, |record| record.is_private)?
            .into_iter()
            .map(|record| record.id)
            .collect())
    }

    async fn visible_records(&self, ids: &[ProfileId]) -> Result<Vec<ProfileRecord>, PortError> {
        self.visible_records_of(ids, |_| true)
    }

    async fn visible_profile(
        &self,
        profile: ProfileId,
    ) -> Result<Option<VisibleProfileRecord>, PortError> {
        self.check_connection()?;
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|row| row.visible && row.record.id == profile)
            .map(|row| VisibleProfileRecord {
                id: row.record.id,
                account: row.account,
                username: row.record.username.clone(),
                display_name: row.record.display_name.clone(),
            }))
    }

    async fn visible_ids_of_account(
        &self,
        account: AccountId,
    ) -> Result<Vec<ProfileId>, PortError> {
        self.check_connection()?;
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|row| row.visible && row.account == account)
            .map(|row| row.record.id)
            .collect())
    }
}
