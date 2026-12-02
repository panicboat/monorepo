use std::fmt::Display;

use tonic::Status;

pub fn unexpected(service: &str, error: impl Display) -> Status {
    eprintln!("{}", unexpected_line(service, &error));
    Status::internal("Internal error")
}

fn unexpected_line(service: &str, error: &impl Display) -> String {
    format!("[{service}] Unexpected error: {error}")
}

#[cfg(test)]
mod tests;
