use domain::media::values::MediaId;
use domain::review::policies::attachment;
use domain::review::values::ReviewRejection;

use super::{GUEST, OTHER_GUEST, profile};

const MEDIA_A: &str = "0190a000-0000-7000-8000-0000000000a1";
const MEDIA_B: &str = "0190a000-0000-7000-8000-0000000000a2";

fn media(values: &[&str]) -> Vec<MediaId> {
    values
        .iter()
        .map(|value| MediaId::parse(value).unwrap())
        .collect()
}

#[test]
fn attachment_accepts_owned_media_from_author_profile() {
    assert_eq!(
        attachment::check(
            profile(GUEST),
            profile(GUEST),
            &media(&[MEDIA_A, MEDIA_B]),
            &[],
            &media(&[MEDIA_B, MEDIA_A]),
        ),
        Ok(())
    );
}

#[test]
fn attachment_rejects_media_not_owned() {
    assert_eq!(
        attachment::check(
            profile(GUEST),
            profile(GUEST),
            &media(&[MEDIA_A, MEDIA_B]),
            &[],
            &media(&[MEDIA_A]),
        ),
        Err(ReviewRejection::MediaNotOwned)
    );
    assert_eq!(
        attachment::check(
            profile(OTHER_GUEST),
            profile(GUEST),
            &media(&[MEDIA_A]),
            &[],
            &[],
        ),
        Err(ReviewRejection::MediaNotOwned)
    );
}

#[test]
fn attachment_rejects_new_media_from_other_profile() {
    assert_eq!(
        attachment::check(
            profile(OTHER_GUEST),
            profile(GUEST),
            &media(&[MEDIA_A]),
            &[],
            &media(&[MEDIA_A]),
        ),
        Err(ReviewRejection::NewMediaByOtherProfile)
    );
}

#[test]
fn attachment_accepts_already_attached_media_from_other_profile_of_author() {
    assert_eq!(
        attachment::check(
            profile(OTHER_GUEST),
            profile(GUEST),
            &media(&[MEDIA_A, MEDIA_B]),
            &media(&[MEDIA_B, MEDIA_A]),
            &[],
        ),
        Ok(())
    );
}

#[test]
fn attachment_accepts_no_media_from_other_profile() {
    assert_eq!(
        attachment::check(
            profile(OTHER_GUEST),
            profile(GUEST),
            &[],
            &media(&[MEDIA_A]),
            &[],
        ),
        Ok(())
    );
}

#[test]
fn attachment_checks_only_media_not_yet_attached() {
    let requested = media(&[MEDIA_A, MEDIA_B]);
    let attached = media(&[MEDIA_A]);
    let owned = media(&[MEDIA_B]);

    assert_eq!(
        attachment::check(
            profile(GUEST),
            profile(GUEST),
            &requested,
            &attached,
            &owned
        ),
        Ok(())
    );
    assert_eq!(
        attachment::check(
            profile(OTHER_GUEST),
            profile(GUEST),
            &requested,
            &attached,
            &owned
        ),
        Err(ReviewRejection::NewMediaByOtherProfile)
    );
}
