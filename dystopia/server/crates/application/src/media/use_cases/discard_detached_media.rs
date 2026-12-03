use std::collections::HashSet;
use std::sync::Arc;

use domain::media::values::MediaId;

use super::delete_files::delete_files;
use crate::media::ports::{MediaRepository, MediaStorage, MediaUsage};
use crate::shared::PortError;

pub struct DiscardDetachedMedia {
    repository: Arc<dyn MediaRepository>,
    storage: Arc<dyn MediaStorage>,
    usage: Arc<dyn MediaUsage>,
}

impl DiscardDetachedMedia {
    pub fn new(
        repository: Arc<dyn MediaRepository>,
        storage: Arc<dyn MediaStorage>,
        usage: Arc<dyn MediaUsage>,
    ) -> DiscardDetachedMedia {
        DiscardDetachedMedia {
            repository,
            storage,
            usage,
        }
    }

    pub async fn call(&self, ids: &[MediaId]) -> Result<(), PortError> {
        let mut seen = HashSet::new();
        let ids: Vec<MediaId> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
        if ids.is_empty() {
            return Ok(());
        }
        let in_use: HashSet<MediaId> = self.usage.in_use(&ids).await?.into_iter().collect();
        let detached: Vec<MediaId> = ids.into_iter().filter(|id| !in_use.contains(id)).collect();
        if detached.is_empty() {
            return Ok(());
        }
        for media in self.repository.find_many(&detached).await? {
            // The row outlives a refused delete, so a later purge of the uploading profile still finds the file.
            if delete_files(self.storage.as_ref(), &media).await? {
                self.repository.delete(media.id).await?;
            }
        }
        Ok(())
    }
}
