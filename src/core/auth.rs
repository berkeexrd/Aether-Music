//! Local account authentication.
//!
//! Accounts live in the same SQLite file as the library, so the app works
//! fully offline. Passwords are stored as `sha256(salt + password)` with a
//! per-user random salt — good enough for a local desktop app, and it keeps
//! plaintext out of the database.
//!
//! Sessions are kept in memory: a token is handed to the frontend on sign-in
//! and resolved back to a user id on every user-scoped command. Restarting the
//! app simply signs everyone out, which is the expected behaviour here.

use std::collections::HashMap;
use std::path::PathBuf;

use parking_lot::RwLock;
use sha2::{Digest, Sha256};

/// In-memory session table: token -> user id.
#[derive(Default)]
pub struct SessionStore {
    tokens: RwLock<HashMap<String, String>>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mint a fresh token for `user_id`.
    pub fn issue(&self, user_id: &str) -> String {
        let token = uuid::Uuid::new_v4().to_string();
        self.tokens.write().insert(token.clone(), user_id.to_string());
        token
    }

    /// Resolve a token to its user id, if the session is still alive.
    #[allow(dead_code)] // used by the token-based session lookup path
    pub fn resolve(&self, token: &str) -> Option<String> {
        self.tokens.read().get(token).cloned()
    }

    /// Drop a single session (sign-out).
    pub fn revoke(&self, token: &str) {
        self.tokens.write().remove(token);
    }
}

/// `sha256(salt + password)`, hex encoded.
pub fn hash_password(salt: &str, password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(password.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time-ish comparison so a wrong password never short-circuits early.
pub fn verify_password(salt: &str, password: &str, expected: &str) -> bool {
    let actual = hash_password(salt, password);
    if actual.len() != expected.len() {
        return false;
    }
    actual
        .bytes()
        .zip(expected.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Split a stored `salt$hash` pair.
pub fn split_stored(stored: &str) -> Option<(&str, &str)> {
    stored.split_once('$')
}

/// Build the value we persist in `users.password_hash`.
pub fn encode_stored(salt: &str, hash: &str) -> String {
    format!("{salt}${hash}")
}

/// A random salt for a new account.
pub fn new_salt() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Pick a stable avatar colour from a palette, derived from the username.
pub fn avatar_color_for(username: &str) -> &'static str {
    const PALETTE: [&str; 8] = [
        "#7c5cff", "#ff5c7c", "#3fb984", "#f5a524", "#38bdf8", "#c084fc", "#fb7185", "#34d399",
    ];
    let sum: u32 = username.bytes().map(u32::from).sum();
    PALETTE[(sum as usize) % PALETTE.len()]
}

/// SHA-256 hex digest of an opaque session token for safe DB storage.
pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn app_data_dir() -> PathBuf {
    let dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AetherMusic");
    std::fs::create_dir_all(&dir).ok();
    dir
}

pub fn session_token_path() -> PathBuf {
    app_data_dir().join("session.token")
}

pub fn save_persisted_token(token: &str) {
    let path = session_token_path();
    let _ = std::fs::write(path, token.as_bytes());
}

pub fn load_persisted_token() -> Option<String> {
    let raw = std::fs::read_to_string(session_token_path()).ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn clear_persisted_token() {
    let _ = std::fs::remove_file(session_token_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_round_trips() {
        let salt = new_salt();
        let hash = hash_password(&salt, "hunter2");
        assert!(verify_password(&salt, "hunter2", &hash));
        assert!(!verify_password(&salt, "hunter3", &hash));
    }

    #[test]
    fn stored_pair_splits() {
        let salt = new_salt();
        let stored = encode_stored(&salt, &hash_password(&salt, "pw"));
        let (s, h) = split_stored(&stored).expect("pair");
        assert_eq!(s, salt);
        assert!(verify_password(s, "pw", h));
    }

    #[test]
    fn sessions_issue_and_revoke() {
        let store = SessionStore::new();
        let token = store.issue("user-1");
        assert_eq!(store.resolve(&token).as_deref(), Some("user-1"));
        store.revoke(&token);
        assert!(store.resolve(&token).is_none());
    }
}
