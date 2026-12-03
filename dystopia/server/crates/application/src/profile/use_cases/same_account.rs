use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

pub struct SameAccount {
    repository: Arc<dyn ProfileRepository>,
}

impl SameAccount {
    pub fn new(repository: Arc<dyn ProfileRepository>) -> SameAccount {
        SameAccount { repository }
    }

    pub async fn call(&self, first: ProfileId, second: ProfileId) -> Result<bool, PortError> {
        let first = self.repository.account_of(first).await?;
        let second = self.repository.account_of(second).await?;
        Ok(matches!((first, second), (Some(first), Some(second)) if first == second))
    }
}
