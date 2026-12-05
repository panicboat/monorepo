use std::fmt;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::json;

const PEM_LABELS: [&str; 2] = ["EC PRIVATE KEY", "PRIVATE KEY"];
const TOKEN_LIFETIME: TimeDelta = TimeDelta::hours(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VapidKeyError;

impl fmt::Display for VapidKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the VAPID private key is not a P-256 private key PEM")
    }
}

impl std::error::Error for VapidKeyError {}

pub struct VapidKey {
    key_pair: EcdsaKeyPair,
    public_key: String,
}

impl VapidKey {
    pub fn from_pem(pem: &str) -> Result<VapidKey, VapidKeyError> {
        let der = pem_body(pem).ok_or(VapidKeyError)?;
        let key_pair = EcdsaKeyPair::from_private_key_der(&ECDSA_P256_SHA256_FIXED_SIGNING, &der)
            .map_err(|_| VapidKeyError)?;
        let public_key = URL_SAFE_NO_PAD.encode(key_pair.public_key().as_ref());
        Ok(VapidKey {
            key_pair,
            public_key,
        })
    }

    pub fn public_key(&self) -> &str {
        &self.public_key
    }

    pub fn authorization(
        &self,
        audience: &str,
        subject: &str,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let header = URL_SAFE_NO_PAD.encode(json!({ "typ": "JWT", "alg": "ES256" }).to_string());
        let claims = json!({
            "aud": audience,
            "exp": (now + TOKEN_LIFETIME).timestamp(),
            "sub": subject,
        });
        let signing_input = format!("{header}.{}", URL_SAFE_NO_PAD.encode(claims.to_string()));
        let signature = self
            .key_pair
            .sign(&SystemRandom::new(), signing_input.as_bytes())
            .ok()?;
        Some(format!(
            "vapid t={signing_input}.{}, k={}",
            URL_SAFE_NO_PAD.encode(signature.as_ref()),
            self.public_key
        ))
    }
}

fn pem_body(pem: &str) -> Option<Vec<u8>> {
    let mut lines = pem.lines().map(str::trim);
    let label = lines.find_map(|line| {
        PEM_LABELS
            .into_iter()
            .find(|label| line == format!("-----BEGIN {label}-----"))
    })?;
    let end = format!("-----END {label}-----");
    let mut body = String::new();
    for line in lines {
        if line == end {
            return STANDARD.decode(body).ok();
        }
        body.push_str(line);
    }
    None
}

#[cfg(test)]
mod tests;
