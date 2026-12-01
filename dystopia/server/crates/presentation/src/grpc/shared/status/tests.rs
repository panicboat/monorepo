use super::*;

#[test]
fn the_unexpected_error_line_names_the_service() {
    assert_eq!(
        unexpected_line("media.v1.media_service", &"boom"),
        "[media.v1.media_service] Unexpected error: boom"
    );
}

#[test]
fn answers_internal_without_the_error() {
    let status = unexpected("media.v1.media_service", "secret detail");

    assert_eq!(status.code(), tonic::Code::Internal);
    assert_eq!(status.message(), "Internal error");
}
