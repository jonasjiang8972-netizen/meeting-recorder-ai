//! AES-256-GCM sealing of secrets kept in the database (voiceprints, and on
//! the web server webhook addresses and the mail password).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, ensure, Result};
use rand::RngCore;

pub type Key = [u8; 32];

pub fn new_key() -> Key {
    let mut k = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut k);
    k
}

/// `context` is authenticated too, so a sealed value cannot be moved to another place.
pub fn seal(key: &Key, context: &str, plain: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let body = Aes256Gcm::new(key.into())
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad: context.as_bytes() })
        .map_err(|_| anyhow!("encryption failed"))?;
    Ok([nonce.as_slice(), &body].concat())
}

pub fn open(key: &Key, context: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    ensure!(sealed.len() > 12, "damaged encrypted value");
    let (nonce, body) = sealed.split_at(12);
    Aes256Gcm::new(key.into())
        .decrypt(Nonce::from_slice(nonce), Payload { msg: body, aad: context.as_bytes() })
        .map_err(|_| anyhow!("cannot be decrypted with this key"))
}
