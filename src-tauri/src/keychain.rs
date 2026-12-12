//! API keys live in the OS keychain (macOS Keychain / Windows Credential
//! Manager). The database stores only the reference; the UI only ever sees
//! the last 4 characters.

use anyhow::Result;

const SERVICE: &str = "ai.meeting-recorder.provider";

pub fn set(reference: &str, secret: &str) -> Result<()> {
    keyring::Entry::new(SERVICE, reference)?.set_password(secret)?;
    Ok(())
}

pub fn get(reference: &str) -> Result<Option<String>> {
    match keyring::Entry::new(SERVICE, reference)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn delete(reference: &str) -> Result<()> {
    match keyring::Entry::new(SERVICE, reference)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn masked(secret: &str) -> String {
    let tail: String = secret.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("••••{tail}")
}
