use std::sync::Arc;

use domain::profile::values::ProfileId;

use crate::footprints::ports::FootprintsRepository;
use crate::shared::{Clock, PortError};

#[derive(Debug, thiserror::Error)]
pub enum MarkReadError {
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct MarkRead {
    footprints: Arc<dyn FootprintsRepository>,
    clock: Arc<dyn Clock>,
}

impl MarkRead {
    pub fn new(footprints: Arc<dyn FootprintsRepository>, clock: Arc<dyn Clock>) -> MarkRead {
        MarkRead { footprints, clock }
    }

    pub async fn call(&self, profile: ProfileId) -> Result<(), MarkReadError> {
        self.footprints.mark_read(profile, self.clock.now()).await?;
        Ok(())
    }
}
