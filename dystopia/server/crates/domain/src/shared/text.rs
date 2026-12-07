pub(crate) fn is_blank(value: &str) -> bool {
    value.chars().all(char::is_whitespace)
}
