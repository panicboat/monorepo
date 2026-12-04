use std::sync::Arc;

use domain::media::values::MediaId;
use domain::profile::values::ProfileId;

use crate::media::ports::MediaRepository;
use crate::shared::PortError;

pub struct SelectOwnedMediaIds {
    repository: Arc<dyn MediaRepository>,
}

impl SelectOwnedMediaIds {
    pub fn new(repository: Arc<dyn MediaRepository>) -> SelectOwnedMediaIds {
        SelectOwnedMediaIds { repository }
    }

    pub async fn call(
        &self,
        uploader: ProfileId,
        ids: &[MediaId],
    ) -> Result<Vec<MediaId>, PortError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        self.repository.owned_ids(uploader, ids).await
    }
}
