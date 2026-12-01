use std::fmt;

use uuid::Uuid;

use crate::shared::uuid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccountId(Uuid);

impl AccountId {
    pub fn new(id: Uuid) -> AccountId {
        AccountId(id)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub fn parse(value: &str) -> Option<AccountId> {
        uuid_format::parse(value).map(AccountId)
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0190a000-0000-7000-8000-000000000001";

    #[test]
    fn parses_only_the_hyphenated_form() {
        let uuid = Uuid::parse_str(ID).unwrap();

        assert_eq!(AccountId::parse(ID), Some(AccountId::new(uuid)));
        assert_eq!(
            AccountId::parse(&ID.to_uppercase()),
            Some(AccountId::new(uuid))
        );
        assert_eq!(AccountId::parse(&uuid.simple().to_string()), None);
        assert_eq!(AccountId::parse(""), None);
    }

    #[test]
    fn displays_as_the_lowercase_hyphenated_text() {
        let id = AccountId::parse(&ID.to_uppercase()).unwrap();

        assert_eq!(id.to_string(), ID);
        assert_eq!(id.as_uuid(), Uuid::parse_str(ID).unwrap());
    }
}
