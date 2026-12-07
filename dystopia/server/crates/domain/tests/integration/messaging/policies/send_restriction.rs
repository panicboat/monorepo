use domain::messaging::policies::{SendRestriction, send_restriction};

#[test]
fn send_restriction_blocks_either_direction() {
    for sender_is_cast in [true, false] {
        for follows_approved in [true, false] {
            assert_eq!(
                send_restriction::decide(true, sender_is_cast, follows_approved),
                Some(SendRestriction::Blocked),
                "cast={sender_is_cast} approved={follows_approved}"
            );
        }
    }
}

#[test]
fn send_restriction_lets_casts_through_and_requires_approval_from_guests() {
    assert_eq!(send_restriction::decide(false, true, false), None);
    assert_eq!(send_restriction::decide(false, true, true), None);
    assert_eq!(send_restriction::decide(false, false, true), None);
    assert_eq!(
        send_restriction::decide(false, false, false),
        Some(SendRestriction::FollowRequired)
    );
}
