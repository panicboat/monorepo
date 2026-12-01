use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub struct PortError(pub Box<dyn Error + Send + Sync>);

impl PortError {
    pub fn new(error: impl Into<Box<dyn Error + Send + Sync>>) -> PortError {
        PortError(error.into())
    }
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.source()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            PortError(Box::new(Outer(std::io::Error::other("refused")))).to_string(),
            "the request failed"
        );
    }

    #[test]
    fn passes_on_the_source_of_the_error_it_wraps() {
        let error = PortError(Box::new(Outer(std::io::Error::other("refused"))));

        assert_eq!(
            error.source().map(ToString::to_string),
            Some("refused".to_string())
        );
        assert!(PortError::new("the connection closed").source().is_none());
    }
}
