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
mod tests {
    use super::*;

    #[test]
    fn the_unexpected_error_line_names_the_service() {
        assert_eq!(
            unexpected_line("media.v1.media_service", &"boom"),
            "[media.v1.media_service] Unexpected error: boom"
        );
    }
}
