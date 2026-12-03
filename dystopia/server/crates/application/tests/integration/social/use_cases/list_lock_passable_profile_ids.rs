use std::collections::HashSet;
use std::sync::atomic::Ordering;

use application::profile::ports::ProfileRecord;

use crate::social::support::{
    ACCOUNT, Fixture, INACTIVE, LOCKED, OTHER, SECOND_LOCKED, UNKNOWN, VIEWER, account, profile,
    record,
};

fn locked(id: &str) -> ProfileRecord {
    ProfileRecord {
        is_private: true,
        ..record(id)
    }
}

#[tokio::test]
async fn passable_includes_unlocked_and_inactive() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(OTHER));
    fx.profiles.add(account(ACCOUNT), locked(INACTIVE));
    fx.profiles.hide_profile(profile(INACTIVE));
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(
            Some(profile(VIEWER)),
            &[
                profile(OTHER),
                profile(INACTIVE),
                profile(LOCKED),
                profile(UNKNOWN),
            ],
        )
        .await
        .unwrap();

    assert_eq!(
        passable,
        HashSet::from([profile(OTHER), profile(INACTIVE), profile(UNKNOWN)])
    );
}

#[tokio::test]
async fn passable_includes_locked_viewer_and_approved_followees() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), locked(VIEWER));
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));
    fx.profiles.add(account(ACCOUNT), locked(SECOND_LOCKED));
    fx.follows.add_approved(profile(VIEWER), profile(LOCKED));

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(
            Some(profile(VIEWER)),
            &[profile(VIEWER), profile(LOCKED), profile(SECOND_LOCKED)],
        )
        .await
        .unwrap();

    assert_eq!(passable, HashSet::from([profile(VIEWER), profile(LOCKED)]));
}

#[tokio::test]
async fn passable_excludes_pending_follow() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));
    fx.follows.add_pending(profile(VIEWER), profile(LOCKED));

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[profile(LOCKED)])
        .await
        .unwrap();

    assert!(passable.is_empty());
}

#[tokio::test]
async fn passable_ignores_follows_by_other_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));
    fx.follows.add_approved(profile(OTHER), profile(LOCKED));

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[profile(LOCKED)])
        .await
        .unwrap();

    assert!(passable.is_empty());
}

#[tokio::test]
async fn passable_without_viewer_is_only_unlocked() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(OTHER));
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));
    fx.follows.add_approved(profile(VIEWER), profile(LOCKED));

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(None, &[profile(OTHER), profile(LOCKED)])
        .await
        .unwrap();

    assert_eq!(passable, HashSet::from([profile(OTHER)]));
}

#[tokio::test]
async fn passable_skips_the_follow_lookup_when_nothing_is_locked() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(OTHER));
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[profile(OTHER)])
        .await
        .unwrap();

    assert_eq!(passable, HashSet::from([profile(OTHER)]));
}

#[tokio::test]
async fn passable_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let passable = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[])
        .await
        .unwrap();

    assert!(passable.is_empty());
}

#[tokio::test]
async fn passable_fails_with_port_when_the_profile_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[profile(LOCKED)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn passable_fails_with_port_when_the_follow_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), locked(LOCKED));
    fx.follows.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_lock_passable_profile_ids()
        .call(Some(profile(VIEWER)), &[profile(LOCKED)])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
