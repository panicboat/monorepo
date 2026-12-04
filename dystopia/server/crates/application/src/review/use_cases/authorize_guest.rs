use std::sync::Arc;

use domain::identity::values::{AccountId, Role};

use crate::identity::use_cases::GetAccountRole;
use crate::shared::PortError;

pub struct AuthorizeGuest {
    role: Arc<GetAccountRole>,
}

impl AuthorizeGuest {
    pub const GUEST_ONLY: &'static str = "Guest only";

    pub fn new(role: Arc<GetAccountRole>) -> AuthorizeGuest {
        AuthorizeGuest { role }
    }

    pub async fn call(&self, account: AccountId) -> Result<bool, PortError> {
        Ok(self.role.call(account).await? == Some(Role::Guest))
    }
}
