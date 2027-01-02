//! Webhook addresses, the mail password and voiceprints at rest (PRD 5.15 W4,
//! W1). A server has no OS keychain, so they are sealed with AES-256-GCM. The
//! key is not in the database: a copied database file alone reveals nothing.

use crate::state::Shared;
use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use mra_core::sealed::{self, Key};
use sha2::{Digest, Sha256};
use std::path::Path;

const FILE: &str = "secret.key";

/// From MRA_SECRET_KEY, else from `secret.key` in the data directory, which is
/// created on first start, readable by the server's user only.
pub fn key(data_dir: &Path) -> Result<Key> {
    match std::env::var("MRA_SECRET_KEY").ok().filter(|v| !v.trim().is_empty()) {
        Some(v) => Ok(Sha256::digest(v.trim().as_bytes()).into()),
        None => key_file(&data_dir.join(FILE)),
    }
}

fn key_file(path: &Path) -> Result<Key> {
    if path.exists() {
        let s = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        let v = STANDARD.decode(s.trim()).ok().and_then(|v| v.try_into().ok());
        return v.ok_or_else(|| anyhow!("{} is damaged; restore it from a backup, or delete it and enter push targets again", path.display()));
    }
    let key = sealed::new_key();
    let mut opt = std::fs::OpenOptions::new();
    opt.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opt, 0o600);
    let mut f = opt.open(path).with_context(|| path.display().to_string())?;
    std::io::Write::write_all(&mut f, STANDARD.encode(key).as_bytes())?;
    f.sync_all()?;
    Ok(key)
}

fn setting(name: &str) -> String {
    format!("secret:{name}")
}

pub fn set(state: &Shared, name: &str, plain: &str) -> Result<()> {
    let v = STANDARD.encode(sealed::seal(&state.secret_key, name, plain.as_bytes())?);
    state.db.lock().unwrap().set_setting(&setting(name), &v)
}

/// None when nothing is stored; an error when the key has changed since.
pub fn get(state: &Shared, name: &str) -> Result<Option<String>> {
    let Some(v) = state.db.lock().unwrap().get_setting(&setting(name))?.filter(|v| !v.is_empty()) else { return Ok(None) };
    let plain = STANDARD
        .decode(v)
        .ok()
        .and_then(|b| sealed::open(&state.secret_key, name, &b).ok())
        .ok_or_else(|| anyhow!("secret_key: the server's key changed, so this target must be entered again"))?;
    Ok(Some(String::from_utf8(plain)?))
}

pub fn delete(state: &Shared, name: &str) -> Result<()> {
    state.db.lock().unwrap().conn.execute("DELETE FROM settings WHERE key=?1", [setting(name)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_file_is_kept_private_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(FILE);
        let k = key_file(&p).unwrap();
        assert_eq!(key_file(&p).unwrap(), k);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&p).unwrap().permissions()) & 0o777, 0o600);
        std::fs::write(&p, "nonsense").unwrap();
        assert!(key_file(&p).is_err());
    }

    #[test]
    fn sealed_in_the_database_and_bound_to_the_key() {
        let mut s = crate::state::tests::state();
        set(&s, "push:slack", "https://hooks.slack.com/services/T/B/x").unwrap();
        let raw = s.db.lock().unwrap().get_setting("secret:push:slack").unwrap().unwrap();
        assert!(!raw.contains("hooks") && !String::from_utf8_lossy(&STANDARD.decode(&raw).unwrap()).contains("hooks"));
        assert_eq!(get(&s, "push:slack").unwrap().unwrap(), "https://hooks.slack.com/services/T/B/x");
        std::sync::Arc::get_mut(&mut s).unwrap().secret_key = sealed::new_key();
        assert!(get(&s, "push:slack").unwrap_err().to_string().starts_with("secret_key"));
        delete(&s, "push:slack").unwrap();
        assert!(get(&s, "push:slack").unwrap().is_none());
    }
}
