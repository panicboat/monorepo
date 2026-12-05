use std::sync::LazyLock;

use regex::Regex;

static KEY_FORMAT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[A-Za-z0-9_-]{1,256}={0,2}\z").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PushKey(String);

impl PushKey {
    pub fn parse(value: &str) -> Option<PushKey> {
        KEY_FORMAT
            .is_match(value)
            .then(|| PushKey(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
