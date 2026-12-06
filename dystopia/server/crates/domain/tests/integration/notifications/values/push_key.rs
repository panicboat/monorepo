use domain::notifications::values::PushKey;

#[test]
fn accepts_base64url_with_up_to_two_padding_characters() {
    for key in [
        "BKey",
        "auth",
        "a",
        "A-z_09",
        "abc=",
        "abc==",
        &"a".repeat(256),
        &format!("{}==", "a".repeat(256)),
    ] {
        assert_eq!(
            PushKey::parse(key).map(|parsed| parsed.as_str().to_string()),
            Some(key.to_string()),
            "{key:?}"
        );
    }
}

#[test]
fn rejects_malformed_keys() {
    for key in [
        "",
        "=",
        "abc===",
        "a=b",
        "a+b",
        "a/b",
        "a b",
        "abc\n",
        "鍵",
        &"a".repeat(257),
    ] {
        assert!(PushKey::parse(key).is_none(), "{key:?}");
    }
}
