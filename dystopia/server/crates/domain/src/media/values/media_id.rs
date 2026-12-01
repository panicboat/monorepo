use std::fmt;

use uuid::Uuid;

use crate::shared::uuid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MediaId(Uuid);

impl MediaId {
    pub fn new(id: Uuid) -> MediaId {
        MediaId(id)
    }

    pub fn generate() -> MediaId {
        MediaId(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub fn parse(value: &str) -> Option<MediaId> {
        uuid_format::parse(value).map(MediaId)
    }
}

impl fmt::Display for MediaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0190a000-0000-7000-8000-0000000000a1";

    #[test]
    fn parses_only_the_hyphenated_form() {
        let uuid = Uuid::parse_str(ID).unwrap();

        assert_eq!(MediaId::parse(ID), Some(MediaId::new(uuid)));
        assert_eq!(MediaId::parse(&ID.to_uppercase()), Some(MediaId::new(uuid)));
        assert_eq!(MediaId::parse(&uuid.simple().to_string()), None);
        assert_eq!(MediaId::parse(""), None);
    }

    #[test]
    fn displays_as_the_lowercase_hyphenated_text() {
        let id = MediaId::parse(&ID.to_uppercase()).unwrap();

        assert_eq!(id.to_string(), ID);
        assert_eq!(id.as_uuid(), Uuid::parse_str(ID).unwrap());
    }

    #[test]
    fn generates_distinct_version_7_ids() {
        let first = MediaId::generate();
        let second = MediaId::generate();

        assert_ne!(first, second);
        assert_eq!(first.as_uuid().get_version_num(), 7);
    }
}
