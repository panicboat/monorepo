use std::sync::atomic::Ordering;

use crate::profile::support::{
    ACCOUNT, Fixture, OTHER_ACCOUNT, OTHER_PROFILE, PROFILE, SECOND_PROFILE, UNKNOWN_PROFILE,
    account, profile, record,
};

fn fixture() -> Fixture {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), record(PROFILE));
    fx.profiles.add(account(ACCOUNT), record(SECOND_PROFILE));
    fx.profiles
        .add(account(OTHER_ACCOUNT), record(OTHER_PROFILE));
    fx
}

#[tokio::test]
async fn same_account_is_true_for_profiles_of_one_account() {
    let fx = fixture();

    let same = fx
        .same_account()
        .call(profile(PROFILE), profile(SECOND_PROFILE))
        .await;

    assert!(same.unwrap());
}

#[tokio::test]
async fn same_account_is_true_for_a_disabled_profile_of_the_account() {
    let fx = fixture();
    fx.profiles.hide_profile(profile(SECOND_PROFILE));

    let same = fx
        .same_account()
        .call(profile(PROFILE), profile(SECOND_PROFILE))
        .await;

    assert!(same.unwrap());
}

#[tokio::test]
async fn same_account_is_false_for_profiles_of_different_accounts() {
    let fx = fixture();

    let same = fx
        .same_account()
        .call(profile(PROFILE), profile(OTHER_PROFILE))
        .await;

    assert!(!same.unwrap());
}

#[tokio::test]
async fn same_account_is_false_when_either_profile_is_missing() {
    let fx = fixture();
    let same_account = fx.same_account();

    for (first, second) in [
        (PROFILE, UNKNOWN_PROFILE),
        (UNKNOWN_PROFILE, PROFILE),
        (UNKNOWN_PROFILE, UNKNOWN_PROFILE),
    ] {
        let same = same_account.call(profile(first), profile(second)).await;

        assert!(!same.unwrap(), "{first} {second}");
    }
}

#[tokio::test]
async fn same_account_fails_with_port_when_the_lookup_fails() {
    let fx = fixture();
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .same_account()
        .call(profile(PROFILE), profile(SECOND_PROFILE))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
