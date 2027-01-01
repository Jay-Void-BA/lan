//! Trust primitives: trust badges, SHA-256 package integrity, key pinning and a pluggable
//! (HMAC-by-default) signature verification framework.
//!
//! The real BiliPai registry signs entries with ECDSA P-256 / Ed25519 / RSA. Those algorithms
//! live behind the [`SignatureVerifier`] trait so the official keys can be plugged in without
//! changing the host. A working HMAC-SHA256 verifier ships out of the box (pure Rust, uses the
//! already-locked `hmac` + `sha2` + `base64` crates) so offline demos and tests can verify
//! key-pinned packages end to end.

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::PluginError;

/// Trust level shown in the Plugin Center next to a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrustBadge {
    /// Signed by the official BiliPai registry key and matching its pin.
    OfficialVerified,
    /// Signed by a community publisher key.
    CommunitySigned,
    /// Installed locally from an unsigned / unpinned source.
    LocalUnverified,
    /// Present on a revocation list.
    Revoked,
}

impl TrustBadge {
    /// Chinese label rendered by the native UI.
    pub fn label_cn(self) -> &'static str {
        match self {
            TrustBadge::OfficialVerified => "官方",
            TrustBadge::CommunitySigned => "已验签",
            TrustBadge::LocalUnverified => "未验证",
            TrustBadge::Revoked => "已吊销",
        }
    }

    /// Whether the plugin should be considered safe to run.
    pub fn is_runnable(self) -> bool {
        !matches!(self, TrustBadge::Revoked)
    }
}

/// A pinned public key / secret identified by a stable key id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedKey {
    /// Registry key identifier (e.g. the registry URL or a `keyId` field).
    pub key_id: String,
    /// Public key PEM, or (for the HMAC verifier) the shared secret material.
    pub key_material: String,
}

/// Pluggable signature verifier. Implement this for ECDSA P-256 / Ed25519 / RSA in production.
pub trait SignatureVerifier {
    /// Verify `signature_b64` over `payload` using `key`. Returns `true` only on success.
    fn verify(
        &self,
        payload: &[u8],
        signature_b64: &str,
        key: &PinnedKey,
    ) -> Result<bool, PluginError>;
}

/// Working HMAC-SHA256 verifier (constant-time compare via `hmac::Mac::verify_slice`).
#[derive(Debug, Default, Clone, Copy)]
pub struct HmacSha256Verifier;

impl SignatureVerifier for HmacSha256Verifier {
    fn verify(
        &self,
        payload: &[u8],
        signature_b64: &str,
        key: &PinnedKey,
    ) -> Result<bool, PluginError> {
        let signature = STANDARD
            .decode(signature_b64.trim())
            .map_err(|err| PluginError::SignatureInvalid(format!("bad base64 signature: {err}")))?;
        let mut mac = Hmac::<Sha256>::new_from_slice(key.key_material.as_bytes())
            .map_err(|err| PluginError::SignatureInvalid(format!("bad HMAC key: {err}")))?;
        mac.update(payload);
        Ok(mac.verify_slice(&signature).is_ok())
    }
}

/// Produce a Base64 HMAC-SHA256 signature (helper for publishers and tests).
pub fn hmac_sha256_base64(key: &[u8], payload: &[u8]) -> Result<String, PluginError> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)
        .map_err(|err| PluginError::SignatureInvalid(format!("bad HMAC key: {err}")))?;
    mac.update(payload);
    Ok(STANDARD.encode(mac.finalize().into_bytes()))
}

/// Lowercase hex SHA-256 of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Verify that `data` hashes to `expected_hex` (case-insensitive). Malformed hex is rejected.
pub fn verify_sha256_hex(data: &[u8], expected_hex: &str) -> Result<bool, PluginError> {
    let expected = expected_hex.trim();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PluginError::SignatureInvalid(format!(
            "malformed SHA-256 hex: {expected_hex}"
        )));
    }
    let actual = sha256_hex(data);
    Ok(actual.eq_ignore_ascii_case(expected))
}

/// Stores first-seen key fingerprints and rejects any later change (TOFU pinning), matching
/// BiliPai's `BpxRegistryKeyPinPolicy`.
#[derive(Debug, Default, Clone)]
pub struct KeyPinStore {
    pins: BTreeMap<String, String>,
}

impl KeyPinStore {
    /// Create an empty pin store.
    pub fn new() -> Self {
        KeyPinStore {
            pins: BTreeMap::new(),
        }
    }

    /// Fingerprint `SHA-256(publicKeyPem.trim())` as lowercase hex.
    pub fn fingerprint_of(public_key_pem: &str) -> String {
        sha256_hex(public_key_pem.trim().as_bytes())
    }

    /// Pin the key on first sight, or verify it is unchanged on later sight.
    pub fn check_and_pin(&mut self, key_id: &str, public_key_pem: &str) -> Result<(), PluginError> {
        let fingerprint = Self::fingerprint_of(public_key_pem);
        match self.pins.get(key_id) {
            None => {
                self.pins.insert(key_id.to_string(), fingerprint);
                Ok(())
            }
            Some(existing) if existing == &fingerprint => Ok(()),
            Some(_) => Err(PluginError::SignatureInvalid(format!(
                "public key changed for '{key_id}' (pin mismatch)"
            ))),
        }
    }

    /// Current fingerprint for a key id, if pinned.
    pub fn fingerprint(&self, key_id: &str) -> Option<&str> {
        self.pins.get(key_id).map(String::as_str)
    }

    /// Number of pinned keys.
    pub fn len(&self) -> usize {
        self.pins.len()
    }

    /// Whether the store holds no pins.
    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }
}
