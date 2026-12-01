use std::fmt;

use uuid::Uuid;

use crate::shared::uuid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileId(Uuid);

impl ProfileId {
    pub fn new(id: Uuid) -> ProfileId {
        ProfileId(id)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub fn parse(value: &str) -> Option<ProfileId> {
        uuid_format::parse(value).map(ProfileId)
    }
}

impl fmt::Display for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0190a000-0000-7000-8000-000000000002";

    #[test]
    fn parses_only_the_hyphenated_form() {
        let uuid = Uuid::parse_str(ID).unwrap();

        assert_eq!(ProfileId::parse(ID), Some(ProfileId::new(uuid)));
        assert_eq!(
            ProfileId::parse(&ID.to_uppercase()),
            Some(ProfileId::new(uuid))
        );
        assert_eq!(ProfileId::parse(&uuid.simple().to_string()), None);
        assert_eq!(ProfileId::parse(""), None);
    }

    #[test]
    fn displays_as_the_lowercase_hyphenated_text() {
        let id = ProfileId::parse(&ID.to_uppercase()).unwrap();

        assert_eq!(id.to_string(), ID);
        assert_eq!(id.as_uuid(), Uuid::parse_str(ID).unwrap());
    }
}
