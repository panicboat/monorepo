use crate::notifications::support::Fixture;

#[test]
fn get_push_config_returns_the_public_key_of_the_sender() {
    let fx = Fixture::new();

    let key = fx.get_push_config(Some(fx.sender.clone())).call();

    assert_eq!(key, "BFakeVapidPublicKey");
}

#[test]
fn get_push_config_returns_an_empty_key_without_a_sender() {
    let fx = Fixture::new();

    let key = fx.get_push_config(None).call();

    assert_eq!(key, "");
}
