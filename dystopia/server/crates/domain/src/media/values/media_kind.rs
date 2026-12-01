#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Image,
    Video,
    Unknown,
}

impl MediaKind {
    pub fn name(&self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Unknown => "unknown",
        }
    }

    pub fn from_name(name: &str) -> MediaKind {
        match name.to_lowercase().as_str() {
            "image" => MediaKind::Image,
            "video" => MediaKind::Video,
            // FALLBACK: Rows written by Ruby may hold a media type this server does not know.
            _ => MediaKind::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_kinds_both_ways() {
        assert_eq!(MediaKind::Image.name(), "image");
        assert_eq!(MediaKind::Video.name(), "video");
        assert_eq!(MediaKind::Unknown.name(), "unknown");
        assert_eq!(MediaKind::from_name("image"), MediaKind::Image);
        assert_eq!(MediaKind::from_name("IMAGE"), MediaKind::Image);
        assert_eq!(MediaKind::from_name("video"), MediaKind::Video);
        assert_eq!(MediaKind::from_name("Video"), MediaKind::Video);
        assert_eq!(MediaKind::from_name("unknown"), MediaKind::Unknown);
        assert_eq!(MediaKind::from_name("gif"), MediaKind::Unknown);
        assert_eq!(MediaKind::from_name(""), MediaKind::Unknown);
    }
}
