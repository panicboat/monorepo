use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use infrastructure::web_push::vapid::VapidKey;
use serde_json::{Value, json};

use super::support::{EC_PRIVATE_KEY_PEM, P384_PRIVATE_KEY_PEM, PKCS8_PRIVATE_KEY_PEM, PUBLIC_KEY};

fn decode(value: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(value).unwrap()
}

#[test]
fn reads_an_ec_private_key_pem_from_opentofu() {
    let key = VapidKey::from_pem(EC_PRIVATE_KEY_PEM).unwrap();

    assert_eq!(key.public_key(), PUBLIC_KEY);
    let point = decode(key.public_key());
    assert_eq!(point.len(), 65);
    assert_eq!(point[0], 0x04);
    assert_eq!(
        VapidKey::from_pem(PKCS8_PRIVATE_KEY_PEM)
            .unwrap()
            .public_key(),
        PUBLIC_KEY
    );
}

#[test]
fn rejects_an_unreadable_pem() {
    let unreadable = [
        "",
        "not a pem",
        "-----BEGIN EC PRIVATE KEY-----\n!!!\n-----END EC PRIVATE KEY-----\n",
        "-----BEGIN EC PRIVATE KEY-----\nAAAA\n-----END EC PRIVATE KEY-----\n",
        P384_PRIVATE_KEY_PEM,
    ];

    for pem in unreadable {
        assert!(VapidKey::from_pem(pem).is_err(), "{pem}");
    }
}

#[test]
fn signs_a_vapid_jwt_the_public_key_verifies() {
    let key = VapidKey::from_pem(EC_PRIVATE_KEY_PEM).unwrap();
    let now: DateTime<Utc> = DateTime::parse_from_rfc3339("2026-12-05T10:00:00Z")
        .unwrap()
        .into();

    let authorization = key
        .authorization("https://fcm.googleapis.com", "https://dystopia.city", now)
        .unwrap();

    let (token, public_key) = authorization
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .unwrap();
    assert_eq!(public_key, PUBLIC_KEY);
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 3);
    let header: Value = serde_json::from_slice(&decode(parts[0])).unwrap();
    assert_eq!(header, json!({ "typ": "JWT", "alg": "ES256" }));
    let claims: Value = serde_json::from_slice(&decode(parts[1])).unwrap();
    assert_eq!(
        claims,
        json!({
            "aud": "https://fcm.googleapis.com",
            "exp": now.timestamp() + 12 * 60 * 60,
            "sub": "https://dystopia.city",
        })
    );
    let signed = format!("{}.{}", parts[0], parts[1]);
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, decode(PUBLIC_KEY))
        .verify(signed.as_bytes(), &decode(parts[2]))
        .unwrap();
}
