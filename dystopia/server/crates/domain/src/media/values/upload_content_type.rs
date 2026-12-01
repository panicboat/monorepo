use std::sync::LazyLock;

use regex::Regex;

static CONTENT_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A(image|video)/[A-Za-z0-9_.+-]+\z").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadContentType(String);

impl UploadContentType {
    pub fn parse(value: &str) -> Option<UploadContentType> {
        CONTENT_TYPE
            .is_match(value)
            .then(|| UploadContentType(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
