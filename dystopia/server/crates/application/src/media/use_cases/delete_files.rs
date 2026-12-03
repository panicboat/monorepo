use domain::media::entities::Media;

use crate::media::ports::MediaStorage;
use crate::shared::PortError;

pub(super) async fn delete_files(
    storage: &dyn MediaStorage,
    media: &Media,
) -> Result<bool, PortError> {
    // A refused delete does not short-circuit: every key is tried, so it does not strand the other file.
    let mut all_deleted = true;
    for key in media.files() {
        all_deleted &= storage.delete(key).await?;
    }
    Ok(all_deleted)
}
