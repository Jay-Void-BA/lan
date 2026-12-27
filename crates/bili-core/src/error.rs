use thiserror::Error;

use crate::session::StoreError;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Bilibili API error (code {code}): {message}")]
    Api { code: i64, message: String },

    #[error("Image decode failed: {0}")]
    ImageDecode(String),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("WBI keys unavailable: {0}")]
    WbiUnavailable(String),

    #[error("Session store error: {0}")]
    Store(#[from] StoreError),

    #[error("Invalid cookie: {0}")]
    InvalidCookie(String),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Loopback proxy error: {0}")]
    Proxy(String),

    #[error("Playback error: {0}")]
    Playback(String),

    #[error("QR encode error: {0}")]
    QrEncode(String),

    #[error("Danmaku error: {0}")]
    Danmaku(String),
}

pub type BiliError = CoreError;
