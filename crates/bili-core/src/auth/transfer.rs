// BiliPai-compatible device-to-device session transfer (encrypted QR payload).
// Licensed under GNU General Public License v3.0 (GPL-3.0).
//
// Wire format: `lan-transfer://v1/<base64url(envelope_json)>`.
//
// The envelope only carries non-secret routing metadata (version, algorithm,
// nonce). Every secret (SESSDATA, tokens, optional settings/plugin content) is
// sealed inside the AES-256-GCM ciphertext, so the QR string never leaks
// plaintext credentials. The encryption key is derived from a short pairing PIN
// with SHA-256.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::CoreError;
use crate::session::{storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession};

/// Scheme prefix that identifies a Lan transfer QR payload and version 1.
pub const TRANSFER_SCHEME_PREFIX: &str = "lan-transfer://v1/";
/// Internal payload schema version.
pub const TRANSFER_PAYLOAD_VERSION: u32 = 1;
/// Default QR payload lifetime.
pub const DEFAULT_TRANSFER_TTL_MS: u64 = 5 * 60 * 1000;

const TRANSFER_KEY_DOMAIN: &[u8] = b"lan-transfer-v1|";
const NONCE_LEN: usize = 12;
const ALG_LABEL: &str = "AES-256-GCM";

/// Portable, serializable projection of an `AccountCookieSession`'s secrets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferSession {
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
}

impl TransferSession {
    pub fn from_session(session: &AccountCookieSession) -> Self {
        Self {
            mid: session.mid,
            uname: session.uname.clone(),
            face: session.face.clone(),
            sess_data: session.sess_data.clone(),
            bili_jct: session.bili_jct.clone(),
            dede_user_id: session.dede_user_id.clone(),
            access_token: session.access_token.clone(),
            refresh_token: session.refresh_token.clone(),
            access_token_platform: session.access_token_platform,
            web_refresh_token: session.web_refresh_token.clone(),
        }
    }

    pub fn to_session(&self) -> AccountCookieSession {
        AccountCookieSession {
            storage_key: storage_key_for_sessdata(&self.sess_data),
            mid: self.mid,
            uname: self.uname.clone(),
            face: self.face.clone(),
            sess_data: self.sess_data.clone(),
            bili_jct: self.bili_jct.clone(),
            dede_user_id: self.dede_user_id.clone(),
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            access_token_platform: self.access_token_platform,
            web_refresh_token: self.web_refresh_token.clone(),
            updated_at_ms: 0,
        }
    }
}

/// Decrypted transfer payload carried inside the encrypted QR.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferPayload {
    pub version: u32,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub session: TransferSession,
    #[serde(default)]
    pub settings_json: Option<String>,
    #[serde(default)]
    pub plugins_json: Option<String>,
}

impl TransferPayload {
    pub fn new(session: &AccountCookieSession, created_at_ms: u64, ttl_ms: u64) -> Self {
        Self {
            version: TRANSFER_PAYLOAD_VERSION,
            created_at_ms,
            expires_at_ms: created_at_ms.saturating_add(ttl_ms),
            session: TransferSession::from_session(session),
            settings_json: None,
            plugins_json: None,
        }
    }

    pub fn with_content(
        mut self,
        settings_json: Option<String>,
        plugins_json: Option<String>,
    ) -> Self {
        self.settings_json = settings_json;
        self.plugins_json = plugins_json;
        self
    }

    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.expires_at_ms
    }
}

#[derive(Serialize, Deserialize)]
struct TransferEnvelope {
    v: u32,
    alg: String,
    nonce: String,
    ciphertext: String,
}

fn derive_key(pin: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(TRANSFER_KEY_DOMAIN);
    hasher.update(pin.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(digest.as_slice());
    key
}

fn cipher_for(pin: &str) -> Result<Aes256Gcm, CoreError> {
    let key = derive_key(pin);
    Aes256Gcm::new_from_slice(&key)
        .map_err(|err| CoreError::Auth(format!("transfer cipher init failed: {err}")))
}

/// Serializes and encrypts `payload` into a `lan-transfer://v1/...` QR string.
pub fn export_transfer_qr_payload(
    payload: &TransferPayload,
    pin: &str,
) -> Result<String, CoreError> {
    if pin.is_empty() {
        return Err(CoreError::InvalidInput(
            "transfer pairing PIN must not be empty".to_string(),
        ));
    }
    let cipher = cipher_for(pin)?;
    let plaintext = serde_json::to_vec(payload)?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_slice())
        .map_err(|_| CoreError::Auth("transfer payload encryption failed".to_string()))?;

    let envelope = TransferEnvelope {
        v: TRANSFER_PAYLOAD_VERSION,
        alg: ALG_LABEL.to_string(),
        nonce: URL_SAFE_NO_PAD.encode(nonce_bytes),
        ciphertext: URL_SAFE_NO_PAD.encode(ciphertext),
    };
    let envelope_json = serde_json::to_vec(&envelope)?;
    Ok(format!(
        "{}{}",
        TRANSFER_SCHEME_PREFIX,
        URL_SAFE_NO_PAD.encode(envelope_json)
    ))
}

/// Decrypts and validates a `lan-transfer://v1/...` QR string against `pin` and `now_ms`.
pub fn import_transfer_qr_payload(
    encoded: &str,
    pin: &str,
    now_ms: u64,
) -> Result<TransferPayload, CoreError> {
    let body = encoded
        .trim()
        .strip_prefix(TRANSFER_SCHEME_PREFIX)
        .ok_or_else(|| CoreError::Auth("transfer payload scheme is invalid".to_string()))?;
    if pin.is_empty() {
        return Err(CoreError::InvalidInput(
            "transfer pairing PIN must not be empty".to_string(),
        ));
    }

    let envelope_bytes = URL_SAFE_NO_PAD
        .decode(body.as_bytes())
        .map_err(|err| CoreError::Auth(format!("transfer payload is not valid base64: {err}")))?;
    let envelope: TransferEnvelope = serde_json::from_slice(&envelope_bytes)?;
    if envelope.v != TRANSFER_PAYLOAD_VERSION || envelope.alg != ALG_LABEL {
        return Err(CoreError::Auth(
            "unsupported transfer payload version".to_string(),
        ));
    }

    let nonce_bytes = URL_SAFE_NO_PAD
        .decode(envelope.nonce.as_bytes())
        .map_err(|err| CoreError::Auth(format!("transfer payload nonce is invalid: {err}")))?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err(CoreError::Auth(
            "transfer payload nonce has wrong length".to_string(),
        ));
    }
    let ciphertext = URL_SAFE_NO_PAD
        .decode(envelope.ciphertext.as_bytes())
        .map_err(|err| CoreError::Auth(format!("transfer payload ciphertext is invalid: {err}")))?;

    let cipher = cipher_for(pin)?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_slice())
        .map_err(|_| {
            CoreError::Auth(
                "transfer payload authentication failed (wrong PIN or corrupt payload)"
                    .to_string(),
            )
        })?;

    let payload: TransferPayload = serde_json::from_slice(&plaintext)?;
    if payload.version != TRANSFER_PAYLOAD_VERSION {
        return Err(CoreError::Auth(
            "transfer payload internal version mismatch".to_string(),
        ));
    }
    if payload.is_expired(now_ms) {
        return Err(CoreError::Auth("transfer payload has expired".to_string()));
    }
    Ok(payload)
}
