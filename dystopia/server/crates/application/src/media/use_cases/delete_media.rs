use std::sync::Arc;

use domain::media::values::MediaId;
use domain::profile::values::ProfileId;

use crate::media::ports::{MediaRepository, MediaStorage};
use crate::shared::PortError;

#[derive(Debug, thiserror::Error)]
pub enum DeleteMediaError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media was not uploaded by the profile")]
    NotOwned,
    #[error("a file of the media could not be deleted")]
    FileNotDeleted,
    #[error(transparent)]
    Port(#[from] PortError),
}

pub struct DeleteMedia {
    repository: Arc<dyn MediaRepository>,
    storage: Arc<dyn MediaStorage>,
}

impl DeleteMedia {
    pub fn new(
        repository: Arc<dyn MediaRepository>,
        storage: Arc<dyn MediaStorage>,
    ) -> DeleteMedia {
        DeleteMedia {
            repository,
            storage,
        }
    }

    pub async fn call(&self, id: &str, profile: ProfileId) -> Result<(), DeleteMediaError> {
        let id = MediaId::parse(id).ok_or(DeleteMediaError::NotFound)?;
        let media = self
            .repository
            .find(id)
            .await?
            .ok_or(DeleteMediaError::NotFound)?;
        if !media.uploaded_by(profile) {
            return Err(DeleteMediaError::NotOwned);
        }
        // A refused delete does not short-circuit: every key is tried, so it does not strand the other file.
        let mut all_deleted = true;
        for key in media.files() {
            all_deleted &= self.storage.delete(key).await?;
        }
        if !all_deleted {
            return Err(DeleteMediaError::FileNotDeleted);
        }
        self.repository.delete(id).await?;
        Ok(())
    }
}
