use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub struct PortError(Box<dyn Error + Send + Sync>);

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
