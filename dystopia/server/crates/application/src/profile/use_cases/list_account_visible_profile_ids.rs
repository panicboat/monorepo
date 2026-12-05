use std::sync::Arc;

use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

pub struct ListAccountVisibleProfileIds {
    repository: Arc<dyn ProfileRepository>,
}

impl ListAccountVisibleProfileIds {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> ListAccountVisibleProfileIds {
        ListAccountVisibleProfileIds { repository }
    }

    pub async fn call(&self, account: AccountId) -> Result<Vec<ProfileId>, PortError> {
        self.repository.visible_ids_of_account(account).await
    }
}
