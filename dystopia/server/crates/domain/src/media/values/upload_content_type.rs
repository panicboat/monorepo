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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_image_and_video_types() {
        for content_type in [
            "image/png",
            "video/mp4",
            "image/svg+xml",
            "video/x-matroska",
            "image/vnd.a_b-c",
        ] {
            assert!(
                UploadContentType::parse(content_type).is_some(),
                "{content_type:?}"
            );
        }
        for content_type in [
            "text/plain",
            "image/",
            "image",
            "",
            "image/png ",
            "image/png\n",
            "image/pngé",
            "image/png٣",
            "audio/mp3",
            "ximage/png",
            "image/png/x",
        ] {
            assert!(
                UploadContentType::parse(content_type).is_none(),
                "{content_type:?}"
            );
        }
    }

    #[test]
    fn keeps_the_accepted_value_as_received() {
        let accepted = UploadContentType::parse("image/svg+xml").unwrap();

        assert_eq!(accepted.as_str(), "image/svg+xml");
    }
}
