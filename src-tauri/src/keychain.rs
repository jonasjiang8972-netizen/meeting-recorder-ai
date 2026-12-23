//! API keys live in the OS keychain (macOS Keychain / Windows Credential
//! Manager). The database stores only the reference; the UI only ever sees
//! the last 4 characters.

#[cfg(not(test))]
use anyhow::Result;

#[cfg(not(test))]
const SERVICE: &str = "ai.meeting-recorder.provider";

#[cfg(not(test))]
pub fn set(reference: &str, secret: &str) -> Result<()> {
    keyring::Entry::new(SERVICE, reference)?.set_password(secret)?;
    Ok(())
}

#[cfg(not(test))]
pub fn get(reference: &str) -> Result<Option<String>> {
    match keyring::Entry::new(SERVICE, reference)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(not(test))]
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

/// Tests must not touch the real keychain (and CI has none).
#[cfg(test)]
mod memory {
    use anyhow::Result;
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    static STORE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

    pub fn set(reference: &str, secret: &str) -> Result<()> {
        STORE.lock().unwrap().insert(reference.into(), secret.into());
        Ok(())
    }
    pub fn get(reference: &str) -> Result<Option<String>> {
        Ok(STORE.lock().unwrap().get(reference).cloned())
    }
    pub fn delete(reference: &str) -> Result<()> {
        STORE.lock().unwrap().remove(reference);
        Ok(())
    }
}
#[cfg(test)]
pub use memory::{delete, get, set};
