// Ported from jay3-yy/BiliPai (AccountCookieSession.kt, AccountPurpose.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::auth::app_sign::AppCredential;

pub type CookieMap = BTreeMap<String, String>;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("decryption failed: {0}")]
    DecryptionFailed(String),

    #[error("invalid storage key: {0}")]
    InvalidKey(String),

    #[error("session store error: {0}")]
    Other(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccessTokenPlatform {
    AndroidHd,
    Tv,
    Android,
    Android64,
}

impl AccessTokenPlatform {
    pub fn credential(self) -> AppCredential {
        match self {
            Self::AndroidHd => AppCredential::ANDROID_HD,
            Self::Tv => AppCredential::TV,
            Self::Android => AppCredential::ANDROID,
            Self::Android64 => AppCredential::ANDROID64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AccountSessionIdentity {
    pub mid: Option<u64>,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AccountPurpose {
    Main,
    Recommendation,
    WatchHistory,
    Playback,
}

impl AccountPurpose {
    pub const ALL: [AccountPurpose; 4] = [
        Self::Main,
        Self::Recommendation,
        Self::WatchHistory,
        Self::Playback,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountCookieSession {
    pub storage_key: String,
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub sess_data: String,
    pub bili_jct: String,
    pub dede_user_id: String,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub access_token_platform: Option<AccessTokenPlatform>,
    pub web_refresh_token: Option<String>,
    pub updated_at_ms: u64,
}

impl AccountCookieSession {
    pub fn csrf(&self) -> Option<&str> {
        let trimmed = self.bili_jct.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    pub fn seed_cookie_map(&self) -> CookieMap {
        let mut cookies = CookieMap::new();
        if !self.sess_data.is_empty() {
            cookies.insert("SESSDATA".to_string(), self.sess_data.clone());
        }
        if !self.bili_jct.is_empty() {
            cookies.insert("bili_jct".to_string(), self.bili_jct.clone());
        }
        if !self.dede_user_id.is_empty() {
            cookies.insert("DedeUserID".to_string(), self.dede_user_id.clone());
        } else if self.mid > 0 {
            cookies.insert("DedeUserID".to_string(), self.mid.to_string());
        }
        cookies
    }
}

/// Alias matching Slice 4/5 API signatures while preserving `AccountCookieSession`.
pub type AccountSession = AccountCookieSession;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSummary {
    pub mid: u64,
    pub uname: String,
    pub is_active: bool,
    pub is_tv: bool,
    pub purposes: Vec<AccountPurpose>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionVault {
    pub accounts: BTreeMap<String, AccountCookieSession>,
    pub active_key: Option<String>,
    pub purpose_routes: BTreeMap<AccountPurpose, String>,
    pub buvid3_bindings: BTreeMap<String, String>,
    pub generation: u64,
}

pub fn storage_key_for_sessdata(sess_data: &str) -> String {
    hex::encode(Sha256::digest(sess_data.as_bytes()))
}

pub(crate) fn validate_storage_key(storage_key: &str) -> Result<(), StoreError> {
    if storage_key.is_empty()
        || !storage_key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(StoreError::InvalidKey(format!(
            "unsafe storage key: {storage_key}"
        )));
    }
    Ok(())
}
