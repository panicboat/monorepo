use std::fmt;

use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};
use aws_lc_rs::hkdf::{self, HKDF_SHA256, KeyType, Salt};
use aws_lc_rs::rand;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;

const RECORD_SIZE: u32 = 4096;
const SALT_LENGTH: usize = 16;
const TAG_LENGTH: usize = 16;
const PADDING_DELIMITER: u8 = 0x02;
const KEY_INFO_PREFIX: &[u8] = b"WebPush: info\0";
const CEK_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncryptionError {
    UnreadableReceiverKey,
    PayloadTooLarge,
    Crypto,
}

impl fmt::Display for EncryptionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            EncryptionError::UnreadableReceiverKey => "the subscription keys are unreadable",
            EncryptionError::PayloadTooLarge => "the payload does not fit in one record",
            EncryptionError::Crypto => "the encryption failed",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for EncryptionError {}

struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

pub fn encrypt(plaintext: &[u8], p256dh: &str, auth: &str) -> Result<Vec<u8>, EncryptionError> {
    let sender_key = PrivateKey::generate(&ECDH_P256).map_err(|_| EncryptionError::Crypto)?;
    let mut salt = [0u8; SALT_LENGTH];
    rand::fill(&mut salt).map_err(|_| EncryptionError::Crypto)?;
    seal(plaintext, p256dh, auth, &sender_key, salt)
}

pub fn encrypt_with_fixed_sender_key_and_salt(
    plaintext: &[u8],
    p256dh: &str,
    auth: &str,
    sender_private_key: &[u8],
    salt: [u8; SALT_LENGTH],
) -> Result<Vec<u8>, EncryptionError> {
    let sender_key = PrivateKey::from_private_key(&ECDH_P256, sender_private_key)
        .map_err(|_| EncryptionError::Crypto)?;
    seal(plaintext, p256dh, auth, &sender_key, salt)
}

fn seal(
    plaintext: &[u8],
    p256dh: &str,
    auth: &str,
    sender_key: &PrivateKey,
    salt: [u8; SALT_LENGTH],
) -> Result<Vec<u8>, EncryptionError> {
    if plaintext.len() + 1 + TAG_LENGTH > RECORD_SIZE as usize {
        return Err(EncryptionError::PayloadTooLarge);
    }
    let receiver_public = URL_SAFE_NO_PAD_INDIFFERENT
        .decode(p256dh)
        .map_err(|_| EncryptionError::UnreadableReceiverKey)?;
    let auth_secret = URL_SAFE_NO_PAD_INDIFFERENT
        .decode(auth)
        .map_err(|_| EncryptionError::UnreadableReceiverKey)?;
    let sender_public = sender_key
        .compute_public_key()
        .map_err(|_| EncryptionError::Crypto)?;
    let sender_public = sender_public.as_ref();

    let ecdh_secret = agreement::agree(
        sender_key,
        UnparsedPublicKey::new(&ECDH_P256, &receiver_public),
        EncryptionError::UnreadableReceiverKey,
        |secret| Ok(secret.to_vec()),
    )?;
    let key_info = [KEY_INFO_PREFIX, receiver_public.as_slice(), sender_public].concat();
    let ikm = expand(
        &Salt::new(HKDF_SHA256, &auth_secret).extract(&ecdh_secret),
        &key_info,
        32,
    )?;
    let prk = Salt::new(HKDF_SHA256, &salt).extract(&ikm);
    let cek = expand(&prk, CEK_INFO, 16)?;
    let nonce: [u8; 12] = expand(&prk, NONCE_INFO, 12)?
        .try_into()
        .map_err(|_| EncryptionError::Crypto)?;

    let key =
        LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &cek).map_err(|_| EncryptionError::Crypto)?);
    let mut record = [plaintext, &[PADDING_DELIMITER]].concat();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::empty(),
        &mut record,
    )
    .map_err(|_| EncryptionError::Crypto)?;

    let key_id_length = u8::try_from(sender_public.len()).map_err(|_| EncryptionError::Crypto)?;
    Ok([
        salt.as_slice(),
        &RECORD_SIZE.to_be_bytes(),
        &[key_id_length],
        sender_public,
        &record,
    ]
    .concat())
}

fn expand(prk: &hkdf::Prk, info: &[u8], length: usize) -> Result<Vec<u8>, EncryptionError> {
    let mut out = vec![0u8; length];
    prk.expand(&[info], Length(length))
        .and_then(|okm| okm.fill(&mut out))
        .map_err(|_| EncryptionError::Crypto)?;
    Ok(out)
}
