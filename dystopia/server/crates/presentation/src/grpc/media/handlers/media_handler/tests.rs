use super::*;

#[test]
fn reads_media_types_as_kinds() {
    assert_eq!(kind_of(1), MediaKind::Image);
    assert_eq!(kind_of(2), MediaKind::Video);
    assert_eq!(kind_of(0), MediaKind::Unknown);
    assert_eq!(kind_of(99), MediaKind::Unknown);
    assert_eq!(kind_of(-1), MediaKind::Unknown);
}
