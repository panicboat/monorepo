use domain::identity::values::AccountId;
use uuid::Uuid;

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
