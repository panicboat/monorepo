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
