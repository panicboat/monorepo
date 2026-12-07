use domain::messaging::values::ThreadId;
use uuid::Uuid;

const ID: &str = "0190a000-0000-7000-8000-0000000000e1";

#[test]
fn parses_only_the_hyphenated_form() {
    let uuid = Uuid::parse_str(ID).unwrap();

    assert_eq!(ThreadId::parse(ID), Some(ThreadId::new(uuid)));
    assert_eq!(
        ThreadId::parse(&ID.to_uppercase()),
        Some(ThreadId::new(uuid))
    );
    assert_eq!(ThreadId::parse(&uuid.simple().to_string()), None);
    assert_eq!(ThreadId::parse(""), None);
}

#[test]
fn displays_as_the_lowercase_hyphenated_text() {
    let id = ThreadId::parse(&ID.to_uppercase()).unwrap();

    assert_eq!(id.to_string(), ID);
    assert_eq!(id.as_uuid(), Uuid::parse_str(ID).unwrap());
}

#[test]
fn generates_distinct_version_7_ids() {
    let first = ThreadId::generate();
    let second = ThreadId::generate();

    assert_ne!(first, second);
    assert_eq!(first.as_uuid().get_version_num(), 7);
}
