use crate::media::values::{MediaId, MediaKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EventMedia {
    pub id: MediaId,
    pub kind: MediaKind,
}
