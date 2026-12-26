use thiserror::Error;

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
}
