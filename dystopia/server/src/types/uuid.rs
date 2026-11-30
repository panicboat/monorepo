use std::sync::LazyLock;

use ::uuid::Uuid;
use regex::Regex;

// Uuid::parse_str also accepts the simple, braced and urn forms, which Ruby's UUID_FORMAT rejects.
static UUID_FORMAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\A[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\z")
        .expect("valid regex")
});

pub fn parse(value: &str) -> Option<Uuid> {
    if UUID_FORMAT.is_match(value) {
        Uuid::parse_str(value).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
