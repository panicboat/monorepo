use crate::media::values::MediaId;
use crate::profile::values::ProfileId;
use crate::review::values::ReviewRejection;

pub fn check(
    acting: ProfileId,
    author: ProfileId,
    requested: &[MediaId],
    attached: &[MediaId],
    owned: &[MediaId],
) -> Result<(), ReviewRejection> {
    let new: Vec<&MediaId> = requested
        .iter()
        .filter(|media| !attached.contains(media))
        .collect();
    if !new.iter().all(|media| owned.contains(media)) {
        return Err(ReviewRejection::MediaNotOwned);
    }
    if !new.is_empty() && acting != author {
        return Err(ReviewRejection::NewMediaByOtherProfile);
    }
    Ok(())
}
