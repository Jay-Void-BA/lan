// Shared HTTP, cookie, and JSON parsing helpers for bili-core API clients.
// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{HeaderValue, COOKIE, ORIGIN, REFERER};
use reqwest::redirect;
use serde_json::Value;

use crate::auth::wbi::encode_rfc3986;
use crate::error::BiliError;
use crate::http::{build_cookie_header, DEFAULT_WEB_UA};
use crate::session::AccountSession;

pub(crate) const DEFAULT_API_BASE: &str = "https://api.bilibili.com";
pub(crate) const DEFAULT_VC_BASE: &str = "https://api.vc.bilibili.com";
pub(crate) const DEFAULT_LIVE_BASE: &str = "https://api.live.bilibili.com";

pub(crate) fn build_api_reqwest_client() -> Result<reqwest::Client, BiliError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(redirect::Policy::none())
        .user_agent(DEFAULT_WEB_UA)
        .build()
        .map_err(BiliError::from)
}

pub(crate) fn require_authenticated_session(session: &AccountSession) -> Result<(), BiliError> {
    if session.sess_data.trim().is_empty() {
        return Err(BiliError::AuthRequired);
    }
    Ok(())
}

pub(crate) fn require_csrf(session: &AccountSession) -> Result<&str, BiliError> {
    require_authenticated_session(session)?;
    session.csrf().ok_or(BiliError::AuthRequired)
}

fn cookie_header_for_session(
    session: Option<&AccountSession>,
    fallback_buvid3: &str,
) -> Result<HeaderValue, BiliError> {
    let mut cookies = session
        .map(AccountSession::seed_cookie_map)
        .unwrap_or_default();
    if !fallback_buvid3.trim().is_empty() {
        cookies
            .entry("buvid3".to_string())
            .or_insert_with(|| fallback_buvid3.to_string());
    }
    let header = build_cookie_header(&cookies);
    HeaderValue::from_str(&header).map_err(|err| BiliError::InvalidCookie(err.to_string()))
}

pub(crate) async fn get_json(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
    origin: &str,
    session: Option<&AccountSession>,
    fallback_buvid3: &str,
) -> Result<Value, BiliError> {
    let cookie = cookie_header_for_session(session, fallback_buvid3)?;
    let resp = client
        .get(url)
        .header(REFERER, referer)
        .header(ORIGIN, origin)
        .header(COOKIE, cookie)
        .send()
        .await?
        .error_for_status()?;
    let bytes = resp.bytes().await?;
    serde_json::from_slice(&bytes).map_err(BiliError::from)
}

pub(crate) async fn post_form_json(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
    origin: &str,
    session: &AccountSession,
    fallback_buvid3: &str,
    form: &[(String, String)],
) -> Result<Value, BiliError> {
    let cookie = cookie_header_for_session(Some(session), fallback_buvid3)?;
    let resp = client
        .post(url)
        .header(REFERER, referer)
        .header(ORIGIN, origin)
        .header(COOKIE, cookie)
        .form(form)
        .send()
        .await?
        .error_for_status()?;
    let bytes = resp.bytes().await?;
    serde_json::from_slice(&bytes).map_err(BiliError::from)
}

pub(crate) fn check_api_code(json: &Value) -> Result<(), BiliError> {
    let code = json.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code == 0 {
        return Ok(());
    }
    let message = json
        .get("message")
        .or_else(|| json.get("msg"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Err(BiliError::Api { code, message })
}

pub(crate) fn encode_query_pairs(pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub(crate) fn json_u64(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_i64().and_then(|n| u64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
        .unwrap_or(0)
}

pub(crate) fn json_i64(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        .unwrap_or(0)
}

pub(crate) fn json_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|n| n.is_finite())
}

pub(crate) fn json_bool(v: &Value) -> bool {
    v.as_bool()
        .or_else(|| v.as_i64().map(|n| n != 0))
        .or_else(|| v.as_u64().map(|n| n != 0))
        .unwrap_or(false)
}

pub(crate) fn json_str(v: Option<&Value>) -> String {
    v.and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

pub(crate) fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(crate) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
