use std::sync::atomic::Ordering;

use domain::messaging::policies::SendRestriction;

use crate::messaging::support::{CAST, Fixture, GUEST, OTHER, profile};

#[tokio::test]
async fn check_send_restriction_lets_a_cast_through_without_looking_up_follows() {
    let fx = Fixture::populated();
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let restriction = fx
        .check_send_restriction()
        .call(profile(CAST), profile(GUEST))
        .await
        .unwrap();

    assert_eq!(restriction, None);
}

#[tokio::test]
async fn check_send_restriction_lets_a_guest_through_who_follows_with_approval() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(GUEST), profile(CAST));

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, None);
}

#[tokio::test]
async fn check_send_restriction_requires_a_follow_from_a_guest_who_does_not_follow() {
    let fx = Fixture::populated();

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::FollowRequired));
}

#[tokio::test]
async fn check_send_restriction_requires_a_follow_from_a_guest_whose_request_is_pending() {
    let fx = Fixture::populated();
    fx.follows.add_pending(profile(GUEST), profile(CAST));

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::FollowRequired));
}

#[tokio::test]
async fn check_send_restriction_ignores_an_approved_follow_in_the_other_direction() {
    let fx = Fixture::populated();
    fx.follows.add_approved(profile(CAST), profile(GUEST));

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::FollowRequired));
}

#[tokio::test]
async fn check_send_restriction_treats_a_sender_without_a_visible_role_as_not_a_cast() {
    let fx = Fixture::populated();
    fx.hide_profile(CAST);

    let restriction = fx
        .check_send_restriction()
        .call(profile(CAST), profile(GUEST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::FollowRequired));
}

#[tokio::test]
async fn check_send_restriction_blocks_when_the_sender_blocks_the_recipient() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(CAST), profile(GUEST));
    fx.follows.add_approved(profile(CAST), profile(GUEST));
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let restriction = fx
        .check_send_restriction()
        .call(profile(CAST), profile(GUEST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::Blocked));
}

#[tokio::test]
async fn check_send_restriction_blocks_when_the_recipient_blocks_the_sender() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(CAST), profile(GUEST));
    fx.follows.add_approved(profile(GUEST), profile(CAST));
    fx.profile.profiles.erroring.store(true, Ordering::SeqCst);
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, Some(SendRestriction::Blocked));
}

#[tokio::test]
async fn check_send_restriction_ignores_blocks_between_other_profiles() {
    let fx = Fixture::populated();
    fx.blocks.add(profile(OTHER), profile(CAST));
    fx.follows.add_approved(profile(GUEST), profile(CAST));

    let restriction = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap();

    assert_eq!(restriction, None);
}

#[tokio::test]
async fn check_send_restriction_fails_with_port_when_the_block_lookup_fails() {
    let fx = Fixture::populated();
    fx.blocks.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn check_send_restriction_fails_with_port_when_the_follow_lookup_fails() {
    let fx = Fixture::populated();
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .check_send_restriction()
        .call(profile(GUEST), profile(CAST))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
