use std::sync::LazyLock;

use regex::Regex;
use uuid::Uuid;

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
mod tests;
