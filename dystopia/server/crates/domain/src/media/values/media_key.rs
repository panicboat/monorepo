use std::sync::LazyLock;

use regex::Regex;

use crate::media::values::MediaId;
use crate::profile::values::ProfileId;

static EXTENSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A\.[a-z0-9]{1,10}\z").expect("valid regex"));
static OWNED_TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[0-9a-f-]{36}(\.[a-z0-9]{1,10})?\z").expect("valid regex"));
static OPTIONAL_EXTENSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A(\.[a-z0-9]{1,10})?\z").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaKey(String);

impl MediaKey {
    pub fn issue(profile: ProfileId, media: MediaId, filename: &str) -> MediaKey {
        MediaKey(format!("media/{profile}/{media}{}", extension_of(filename)))
    }

    // The media id stays text: an uppercase id never matches the lowercase key the server issues.
    pub fn issued_to(raw: &str, profile: ProfileId, media_id: &str) -> Option<MediaKey> {
        if media_id.is_empty() {
            return None;
        }
        MediaKey::with_tail(
            raw,
            &format!("media/{profile}/{media_id}"),
            &OPTIONAL_EXTENSION,
        )
    }

    pub fn owned_by(raw: &str, profile: ProfileId) -> Option<MediaKey> {
        MediaKey::with_tail(raw, &format!("media/{profile}/"), &OWNED_TAIL)
    }

    pub fn stored(raw: String) -> Option<MediaKey> {
        (!raw.is_empty()).then_some(MediaKey(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    // Not a regex with the ids embedded: a literal prefix needs no escaping and cannot exceed the regex size limit.
    fn with_tail(raw: &str, prefix: &str, tail: &Regex) -> Option<MediaKey> {
        raw.strip_prefix(prefix)
            .is_some_and(|rest| tail.is_match(rest))
            .then(|| MediaKey(raw.to_string()))
    }
}

fn extension_of(filename: &str) -> String {
    let trimmed = filename.trim_end_matches('/');
    let basename = trimmed.rsplit_once('/').map_or(trimmed, |(_, name)| name);
    let name = basename.trim_start_matches('.');
    // Not Path::extension: it reads "..foo" as extension "foo", File.extname reads none.
    let Some(dot) = name.rfind('.') else {
        return String::new();
    };
    let extension = name[dot..].to_lowercase();
    if EXTENSION.is_match(&extension) {
        extension
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
    const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
    const MEDIA: &str = "0190a000-0000-7000-8000-0000000000a1";
    const OTHER_MEDIA: &str = "0190a000-0000-7000-8000-0000000000a2";

    fn profile(value: &str) -> ProfileId {
        ProfileId::parse(value).unwrap()
    }

    fn media(value: &str) -> MediaId {
        MediaId::parse(value).unwrap()
    }

    fn key_for(profile_id: &str, media_id: &str, extension: &str) -> String {
        format!("media/{profile_id}/{media_id}{extension}")
    }

    #[test]
    fn builds_the_key_from_profile_media_and_extension() {
        assert_eq!(
            MediaKey::issue(profile(PROFILE), media(MEDIA), "photo").as_str(),
            format!("media/{PROFILE}/{MEDIA}")
        );
        assert_eq!(
            MediaKey::issue(profile(PROFILE), media(MEDIA), "photo.png").as_str(),
            format!("media/{PROFILE}/{MEDIA}.png")
        );
    }

    #[test]
    fn lowercases_a_plain_extension() {
        assert_eq!(extension_of("Photo.JPEG"), ".jpeg");
        assert_eq!(extension_of("dir/a.tar.gz"), ".gz");
        assert_eq!(extension_of("photo.0123456789"), ".0123456789");
    }

    #[test]
    fn drops_an_extension_that_is_not_plain() {
        for filename in [
            "photo.p ng",
            "photo.xxxxxxxxxxx",
            "photo.p%2Fg",
            ".bashrc",
            "a.",
            "photo",
            "",
            "photo.png\n",
            "photo.pngé",
        ] {
            assert_eq!(extension_of(filename), "", "{filename:?}");
        }
    }

    #[test]
    fn reads_the_extension_of_the_last_path_segment_like_ruby_file_extname() {
        assert_eq!(extension_of("a.png/"), ".png");
        assert_eq!(extension_of("a.b/c"), "");
        assert_eq!(extension_of("dir/.png"), "");
        assert_eq!(extension_of("..foo"), "");
        assert_eq!(extension_of("...foo.png"), ".png");
        assert_eq!(extension_of("a..png"), ".png");
    }

    #[test]
    fn issues_keys_only_for_the_profile_and_media() {
        let refused = [
            key_for(OTHER_PROFILE, MEDIA, ".png"),
            key_for(PROFILE, OTHER_MEDIA, ".png"),
            format!("media/image/{MEDIA}.png"),
            format!("media/{PROFILE}/../{OTHER_PROFILE}/{MEDIA}.png"),
            format!("{}/extra", key_for(PROFILE, MEDIA, ".png")),
            key_for(PROFILE, MEDIA, ".p ng"),
        ];
        for key in &refused {
            assert!(
                MediaKey::issued_to(key, profile(PROFILE), MEDIA).is_none(),
                "{key:?}"
            );
        }
        let plain = key_for(PROFILE, MEDIA, "");
        let with_extension = key_for(PROFILE, MEDIA, ".png");
        assert_eq!(
            MediaKey::issued_to(&plain, profile(PROFILE), MEDIA)
                .map(|key| key.as_str().to_string()),
            Some(plain)
        );
        assert_eq!(
            MediaKey::issued_to(&with_extension, profile(PROFILE), MEDIA)
                .map(|key| key.as_str().to_string()),
            Some(with_extension.clone())
        );
        assert!(MediaKey::issued_to(&with_extension, profile(PROFILE), "").is_none());
        assert!(
            MediaKey::issued_to(&format!("{with_extension}\n"), profile(PROFILE), MEDIA).is_none()
        );
    }

    #[test]
    fn matches_the_ids_literally_in_the_issued_key() {
        assert!(
            MediaKey::issued_to(&key_for(PROFILE, "m.d", ".png"), profile(PROFILE), "mxd")
                .is_none()
        );
        assert!(
            MediaKey::issued_to(&key_for(PROFILE, "m.d", ".png"), profile(PROFILE), "m.d")
                .is_some()
        );
    }

    #[test]
    fn refuses_an_issued_key_whose_case_differs_from_the_id() {
        let lowercase_key = key_for(PROFILE, MEDIA, ".png");
        let uppercase_key = key_for(PROFILE, &MEDIA.to_uppercase(), ".png");

        assert!(
            MediaKey::issued_to(&lowercase_key, profile(PROFILE), &MEDIA.to_uppercase()).is_none()
        );
        assert!(MediaKey::issued_to(&uppercase_key, profile(PROFILE), MEDIA).is_none());
        assert!(MediaKey::issued_to(&lowercase_key, profile(PROFILE), MEDIA).is_some());
    }

    #[test]
    fn owns_only_keys_under_the_profile() {
        let refused = [
            key_for(OTHER_PROFILE, OTHER_MEDIA, ".png"),
            format!("media/image/{OTHER_MEDIA}.png"),
            format!("media/{PROFILE}/../{OTHER_PROFILE}/{OTHER_MEDIA}.png"),
            "anything".to_string(),
            String::new(),
            format!("media/{PROFILE}/{OTHER_MEDIA}.png/extra"),
            format!("media/{PROFILE}/{OTHER_MEDIA}.p ng"),
            format!("media/{PROFILE}/{OTHER_MEDIA}\n"),
            format!("media/{PROFILE}/not-a-uuid.png"),
            format!("media/{PROFILE}/{}", OTHER_MEDIA.to_uppercase()),
        ];
        for key in &refused {
            assert!(
                MediaKey::owned_by(key, profile(PROFILE)).is_none(),
                "{key:?}"
            );
        }
        let jpg = key_for(PROFILE, OTHER_MEDIA, ".jpg");
        let plain = key_for(PROFILE, OTHER_MEDIA, "");
        assert_eq!(
            MediaKey::owned_by(&jpg, profile(PROFILE)).map(|key| key.as_str().to_string()),
            Some(jpg)
        );
        assert_eq!(
            MediaKey::owned_by(&plain, profile(PROFILE)).map(|key| key.as_str().to_string()),
            Some(plain)
        );
    }

    #[test]
    fn treats_only_an_empty_stored_key_as_absent() {
        assert_eq!(MediaKey::stored(String::new()), None);
        assert_eq!(
            MediaKey::stored("media/image/x.png".to_string())
                .as_ref()
                .map(MediaKey::as_str),
            Some("media/image/x.png")
        );
    }
}
