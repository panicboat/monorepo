use std::collections::HashMap;
use std::sync::Arc;

use domain::media::values::MediaId;

use crate::media::ports::{MediaRepository, MediaStorage};
use crate::shared::{Clock, PortError};

#[derive(Debug, Clone, PartialEq)]
pub struct MediaFile {
    pub id: MediaId,
    pub url: String,
    pub thumbnail_url: Option<String>,
}

pub struct GetMediaFiles {
    repository: Arc<dyn MediaRepository>,
    storage: Arc<dyn MediaStorage>,
    clock: Arc<dyn Clock>,
}

impl GetMediaFiles {
    pub fn new(
        repository: Arc<dyn MediaRepository>,
        storage: Arc<dyn MediaStorage>,
        clock: Arc<dyn Clock>,
    ) -> GetMediaFiles {
        GetMediaFiles {
            repository,
            storage,
            clock,
        }
    }

    pub async fn call(&self, ids: &[MediaId]) -> Result<HashMap<MediaId, MediaFile>, PortError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let now = self.clock.now();
        let mut files = HashMap::new();
        for media in self.repository.find_many(ids).await? {
            let url = match &media.key {
                Some(key) => self.storage.download_url(key, now).await?,
                None => String::new(),
            };
            let thumbnail_url = match &media.thumbnail_key {
                Some(key) => Some(self.storage.download_url(key, now).await?),
                None => None,
            };
            files.insert(
                media.id,
                MediaFile {
                    id: media.id,
                    url,
                    thumbnail_url,
                },
            );
        }
        Ok(files)
    }
}
