use std::sync::Arc;

use domain::media::values::MediaId;
use uuid::Uuid;

use crate::slices::media::repository::MediaRepository;
use crate::slices::media::storage::{Storage, StorageError};

#[derive(Debug, thiserror::Error)]
pub enum DeleteMediaError {
    #[error("the media does not exist")]
    NotFound,
    #[error("the media was not uploaded by the profile")]
    NotOwned,
    #[error("a file of the media could not be deleted")]
    FileNotDeleted,
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub struct DeleteMedia {
    repo: MediaRepository,
    storage: Arc<dyn Storage>,
}

impl DeleteMedia {
    pub fn new(repo: MediaRepository, storage: Arc<dyn Storage>) -> DeleteMedia {
        DeleteMedia { repo, storage }
    }

    pub async fn call(&self, id: &str, profile_id: Uuid) -> Result<(), DeleteMediaError> {
        let id = MediaId::parse(id)
            .ok_or(DeleteMediaError::NotFound)?
            .as_uuid();
        let row = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or(DeleteMediaError::NotFound)?;
        if row.uploader_profile_id != Some(profile_id) {
            return Err(DeleteMediaError::NotOwned);
        }
        // A refused delete does not short-circuit: every key is tried, so it does not strand the other file.
        let mut all_deleted = true;
        for key in [&row.media_key, &row.thumbnail_key]
            .into_iter()
            .flatten()
            .filter(|key| !key.is_empty())
        {
            all_deleted &= self.storage.delete(key).await?;
        }
        if !all_deleted {
            return Err(DeleteMediaError::FileNotDeleted);
        }
        self.repo.delete(id).await?;
        Ok(())
    }
}
