use domain::shared::uuid_format::parse;
use uuid::Uuid;

const ID: &str = "0190a000-0000-7000-8000-0000000000ab";

#[test]
fn accepts_the_hyphenated_form_in_either_case() {
    let expected = Uuid::parse_str(ID).unwrap();

    assert_eq!(parse(ID), Some(expected));
    assert_eq!(parse(&ID.to_uppercase()), Some(expected));
}

#[test]
fn rejects_every_other_form() {
    let id = Uuid::parse_str(ID).unwrap();
    let rejected = [
        id.simple().to_string(),
        id.braced().to_string(),
        id.urn().to_string(),
        format!(" {ID}"),
        format!("{ID} "),
        format!("{ID}\n"),
        String::new(),
    ];

    for value in &rejected {
        assert_eq!(parse(value), None, "{value:?}");
    }
}
