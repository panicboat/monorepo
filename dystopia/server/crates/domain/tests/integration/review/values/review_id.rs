use domain::review::values::ReviewId;
use uuid::Uuid;

const ID: &str = "0190a000-0000-7000-8000-0000000000c1";

#[test]
fn parses_only_the_hyphenated_form() {
    let uuid = Uuid::parse_str(ID).unwrap();

    assert_eq!(ReviewId::parse(ID), Some(ReviewId::new(uuid)));
    assert_eq!(
        ReviewId::parse(&ID.to_uppercase()),
        Some(ReviewId::new(uuid))
    );
    assert_eq!(ReviewId::parse(&uuid.simple().to_string()), None);
    assert_eq!(ReviewId::parse(""), None);
}

#[test]
fn displays_as_the_lowercase_hyphenated_text() {
    let id = ReviewId::parse(&ID.to_uppercase()).unwrap();

    assert_eq!(id.to_string(), ID);
    assert_eq!(id.as_uuid(), Uuid::parse_str(ID).unwrap());
}

#[test]
fn generates_distinct_version_7_ids() {
    let first = ReviewId::generate();
    let second = ReviewId::generate();

    assert_ne!(first, second);
    assert_eq!(first.as_uuid().get_version_num(), 7);
}
