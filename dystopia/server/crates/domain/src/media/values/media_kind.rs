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

    pub fn parse(name: &str) -> Option<MediaKind> {
        match name {
            "image" => Some(MediaKind::Image),
            "video" => Some(MediaKind::Video),
            _ => None,
        }
    }
}
