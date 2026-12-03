use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::identity::ports::AccountRepository;
use application::shared::PortError;
use async_trait::async_trait;
use domain::identity::values::{AccountId, Role};

#[derive(Default)]
pub struct FakeAccountRepository {
    roles: Mutex<HashMap<AccountId, Role>>,
    pub erroring: AtomicBool,
}

impl FakeAccountRepository {
    pub fn new() -> FakeAccountRepository {
        FakeAccountRepository::default()
    }

    pub fn add(&self, account: AccountId, role: Role) {
        self.roles.lock().unwrap().insert(account, role);
    }
}

#[async_trait]
impl AccountRepository for FakeAccountRepository {
    async fn role_of(&self, account: AccountId) -> Result<Option<Role>, PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(self.roles.lock().unwrap().get(&account).copied())
    }
}
