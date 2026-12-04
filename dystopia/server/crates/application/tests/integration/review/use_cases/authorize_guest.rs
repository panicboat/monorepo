use std::sync::atomic::Ordering;

use crate::review::support::{Fixture, GUEST, OPEN_CAST, UNKNOWN_ACCOUNT, account};

#[tokio::test]
async fn authorize_guest_accepts_a_guest_account() {
    let fx = Fixture::new();

    assert!(fx.authorize_guest().call(GUEST.account_id()).await.unwrap());
}

#[tokio::test]
async fn authorize_guest_refuses_a_cast_account() {
    let fx = Fixture::new();

    assert!(
        !fx.authorize_guest()
            .call(OPEN_CAST.account_id())
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn authorize_guest_refuses_an_unknown_account() {
    let fx = Fixture::new();

    assert!(
        !fx.authorize_guest()
            .call(account(UNKNOWN_ACCOUNT))
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn authorize_guest_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.accounts.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .authorize_guest()
        .call(GUEST.account_id())
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
