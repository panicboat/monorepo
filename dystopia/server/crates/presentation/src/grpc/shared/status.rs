use std::fmt::Display;

use tonic::metadata::{MetadataMap, MetadataValue};
use tonic::{Code, Status};

const ERROR_REASON_KEY: &str = "error-reason";

pub fn unexpected(service: &str, error: impl Display) -> Status {
    eprintln!("{}", unexpected_line(service, &error));
    Status::internal("Internal error")
}

pub fn status_with_reason(code: Code, message: &str, reason: &'static str) -> Status {
    let mut metadata = MetadataMap::new();
    metadata.insert(ERROR_REASON_KEY, MetadataValue::from_static(reason));
    Status::with_metadata(code, message, metadata)
}

fn unexpected_line(service: &str, error: &impl Display) -> String {
    format!("[{service}] Unexpected error: {error}")
}

#[cfg(test)]
mod tests;
