//! Typed errors for the BiliPai BPX plugin host.
//!
//! Every fallible surface in this crate returns [`PluginError`]. The variants mirror the
//! failure classes that the host UI (Plugin Center) needs to distinguish: manifest problems,
//! version skew, signature/trust failures, revocation, missing capabilities, SSRF rejection,
//! sandbox budget trips, storage faults, script faults, missing plugins and raw IO.

use thiserror::Error;

/// Errors produced while installing, validating or executing a BPX plugin.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// The manifest failed structural or semantic validation.
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),

    /// The declared `bpx_version` is outside the supported `1..=2` range.
    #[error("unsupported BPX version: {0}")]
    UnsupportedBpxVersion(u32),

    /// A SHA-256 pin or signature did not verify.
    #[error("signature invalid: {0}")]
    SignatureInvalid(String),

    /// The plugin id or package hash is on the revocation list.
    #[error("plugin revoked: {0}")]
    PluginRevoked(String),

    /// The plugin called a capability it did not declare.
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// A network target was rejected by the SSRF guard.
    #[error("SSRF blocked: {0}")]
    SsrfBlocked(String),

    /// The sandbox exceeded its CPU / memory / call budget.
    #[error("sandbox budget exceeded: {0}")]
    BudgetExceeded(String),

    /// The per-account key-value store failed (quota, parsing or disk).
    #[error("storage error: {0}")]
    StorageError(String),

    /// A script fault that the host isolated without crashing.
    #[error("script error: {0}")]
    ScriptError(String),

    /// The referenced plugin or resource does not exist.
    #[error("not found: {0}")]
    NotFound(String),

    /// Raw IO failure surfaced as text (kept `Clone`/`Eq` friendly).
    #[error("io error: {0}")]
    Io(String),
}

impl From<std::io::Error> for PluginError {
    fn from(err: std::io::Error) -> Self {
        PluginError::Io(err.to_string())
    }
}

impl From<serde_json::Error> for PluginError {
    fn from(err: serde_json::Error) -> Self {
        PluginError::StorageError(err.to_string())
    }
}

/// Convenient result alias used across the crate.
pub type PluginResult<T> = Result<T, PluginError>;
