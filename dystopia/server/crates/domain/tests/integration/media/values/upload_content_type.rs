use domain::media::values::UploadContentType;

#[test]
fn allows_only_image_and_video_types() {
    for content_type in [
        "image/png",
        "video/mp4",
        "image/svg+xml",
        "video/x-matroska",
        "image/vnd.a_b-c",
    ] {
        assert!(
            UploadContentType::parse(content_type).is_some(),
            "{content_type:?}"
        );
    }
    for content_type in [
        "text/plain",
        "image/",
        "image",
        "",
        "image/png ",
        "image/png\n",
        "image/pngé",
        "image/png٣",
        "audio/mp3",
        "ximage/png",
        "image/png/x",
    ] {
        assert!(
            UploadContentType::parse(content_type).is_none(),
            "{content_type:?}"
        );
    }
}

#[test]
fn keeps_the_accepted_value_as_received() {
    let accepted = UploadContentType::parse("image/svg+xml").unwrap();

    assert_eq!(accepted.as_str(), "image/svg+xml");
}
