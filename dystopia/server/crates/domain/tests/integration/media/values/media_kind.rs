use domain::media::values::MediaKind;

#[test]
fn names_kinds_both_ways() {
    assert_eq!(MediaKind::Image.name(), "image");
    assert_eq!(MediaKind::Video.name(), "video");
    assert_eq!(MediaKind::Unknown.name(), "unknown");
    assert_eq!(MediaKind::from_name("image"), MediaKind::Image);
    assert_eq!(MediaKind::from_name("IMAGE"), MediaKind::Image);
    assert_eq!(MediaKind::from_name("video"), MediaKind::Video);
    assert_eq!(MediaKind::from_name("Video"), MediaKind::Video);
    assert_eq!(MediaKind::from_name("unknown"), MediaKind::Unknown);
    assert_eq!(MediaKind::from_name("gif"), MediaKind::Unknown);
    assert_eq!(MediaKind::from_name(""), MediaKind::Unknown);
}
