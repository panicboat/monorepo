use std::error::Error;

use application::shared::PortError;

#[derive(Debug, thiserror::Error)]
#[error("the request failed")]
struct Outer(#[source] std::io::Error);

#[test]
fn displays_the_message_of_the_error_it_wraps() {
    assert_eq!(
        PortError::new("the connection closed").to_string(),
        "the connection closed"
    );
    assert_eq!(
        PortError::new(Outer(std::io::Error::other("refused"))).to_string(),
        "the request failed"
    );
}

#[test]
fn passes_on_the_source_of_the_error_it_wraps() {
    let error = PortError::new(Outer(std::io::Error::other("refused")));

    assert_eq!(
        error.source().map(ToString::to_string),
        Some("refused".to_string())
    );
    assert!(PortError::new("the connection closed").source().is_none());
}
