// Ported from jay3-yy/BiliPai (WbiUtils.kt, WbiKeyManager.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use reqwest::header::{ORIGIN, REFERER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;
use tokio::sync::Mutex;
use url::Url;

use crate::error::CoreError;

type HmacSha256 = Hmac<Sha256>;

const WEB_TICKET_HMAC_KEY: &[u8] = b"XgwsnGZ1p";
const BILIBILI_REFERER: &str = "https://www.bilibili.com/";
const BILIBILI_ORIGIN: &str = "https://www.bilibili.com";
const WBI_REFRESH_MARGIN_MS: u64 = 30 * 60 * 1000;
const NAV_TTL_MS: u64 = 24 * 60 * 60 * 1000;
const DEFAULT_TICKET_TTL_SECS: u64 = 24 * 60 * 60;

const DM_IMG_LIST: &str = "[]";
const DM_IMG_STR: &str = "V2ViR0wgMS4wIChPcGVuR0wgRVMgMi4wIENocm9taXVtKQ";
const DM_COVER_IMG_STR: &str = "QU5HTEUgKEFwcGxlKSBBcHBsZSBJbmMu";
const DM_IMG_INTER: &str = r#"{"ds":[],"wh":[0,0,0],"of":[0,0,0]}"#;

pub const MIXIN_KEY_ENC_TAB: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WbiKeys {
    pub img_key: String,
    pub sub_key: String,
    pub expires_at_ms: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WbiSignOptions {
    pub include_dm_img: bool,
}

pub fn mixin_key(img_key: &str, sub_key: &str) -> String {
    let raw: Vec<char> = img_key.chars().chain(sub_key.chars()).collect();
    MIXIN_KEY_ENC_TAB
        .iter()
        .filter_map(|&idx| raw.get(idx).copied())
        .take(32)
        .collect()
}

pub fn gen_web_ticket_hexsign(ts_sec: u64) -> String {
    let mut mac = HmacSha256::new_from_slice(WEB_TICKET_HMAC_KEY)
        .expect("HMAC-SHA256 accepts keys of any length");
    mac.update(format!("ts{ts_sec}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn extract_key_stem(url: &str) -> Option<String> {
    let file_part = url.rsplit('/').next()?;
    let stem = file_part.split('.').next()?;
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

pub(crate) fn encode_rfc3986(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn filter_wbi_value(value: &str) -> String {
    value
        .chars()
        .filter(|c| !matches!(c, '!' | '\'' | '(' | ')' | '*'))
        .collect()
}

pub fn wbi_sign(
    params: BTreeMap<String, String>,
    keys: &WbiKeys,
    wts_sec: u64,
    opts: WbiSignOptions,
) -> BTreeMap<String, String> {
    let mut signed = BTreeMap::new();
    for (k, v) in params {
        signed.insert(k, filter_wbi_value(&v));
    }
    if opts.include_dm_img {
        signed.insert("dm_img_list".to_string(), DM_IMG_LIST.to_string());
        signed.insert("dm_img_str".to_string(), DM_IMG_STR.to_string());
        signed.insert(
            "dm_cover_img_str".to_string(),
            DM_COVER_IMG_STR.to_string(),
        );
        signed.insert("dm_img_inter".to_string(), DM_IMG_INTER.to_string());
    }
    signed.insert("wts".to_string(), wts_sec.to_string());

    let mut hash_input = signed
        .iter()
        .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
        .collect::<Vec<_>>()
        .join("&");

    hash_input.push_str(&mixin_key(&keys.img_key, &keys.sub_key));
    let w_rid = hex::encode(Md5::digest(hash_input.as_bytes()));
    signed.insert("w_rid".to_string(), w_rid);
    signed
}

pub(crate) fn now_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}

fn is_fresh(keys: &WbiKeys, current_ms: u64) -> bool {
    keys.expires_at_ms.saturating_sub(current_ms) >= WBI_REFRESH_MARGIN_MS
}

pub struct WbiKeyManager {
    api_base: String,
    client: reqwest::Client,
    cache: Mutex<Option<WbiKeys>>,
}

impl WbiKeyManager {
    pub fn new(api_base: String, client: reqwest::Client) -> Self {
        Self {
            api_base: api_base.trim_end_matches('/').to_string(),
            client,
            cache: Mutex::new(None),
        }
    }

    pub async fn get_keys(
        &self,
        csrf: Option<&str>,
        force_refresh: bool,
    ) -> Result<WbiKeys, CoreError> {
        let mut guard = self.cache.lock().await;
        if let Some(existing) = guard
            .as_ref()
            .filter(|keys| !force_refresh && is_fresh(keys, now_ms()))
        {
            return Ok(existing.clone());
        }

        let ticket_err = match self.fetch_via_web_ticket(csrf).await {
            Ok(keys) => {
                *guard = Some(keys.clone());
                return Ok(keys);
            }
            Err(err) => err,
        };

        match self.fetch_via_nav().await {
            Ok(keys) => {
                *guard = Some(keys.clone());
                Ok(keys)
            }
            Err(nav_err) => Err(CoreError::WbiUnavailable(format!(
                "ticket failed: {ticket_err}; nav failed: {nav_err}"
            ))),
        }
    }

    pub async fn invalidate(&self) {
        *self.cache.lock().await = None;
    }

    async fn fetch_via_web_ticket(&self, csrf: Option<&str>) -> Result<WbiKeys, CoreError> {
        let ts_sec = now_sec();
        let hexsign = gen_web_ticket_hexsign(ts_sec);
        let endpoint = format!(
            "{}/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket",
            self.api_base
        );
        let mut url = Url::parse(&endpoint).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("key_id", "ec02")
            .append_pair("hexsign", &hexsign)
            .append_pair("context[ts]", &ts_sec.to_string())
            .append_pair("csrf", csrf.unwrap_or(""));

        let resp = self
            .client
            .post(url.as_str())
            .header(REFERER, BILIBILI_REFERER)
            .header(ORIGIN, BILIBILI_ORIGIN)
            .send()
            .await?
            .error_for_status()?;
        let bytes = resp.bytes().await?;
        let json: Value = serde_json::from_slice(&bytes)?;

        let code = json.get("code").and_then(Value::as_i64).unwrap_or(-1);
        if code != 0 {
            let message = json
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Err(CoreError::Api { code, message });
        }

        let data = json
            .get("data")
            .ok_or_else(|| CoreError::WbiUnavailable("GenWebTicket missing data".to_string()))?;
        let img_url = data
            .pointer("/nav/img")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::WbiUnavailable("GenWebTicket missing nav.img".to_string()))?;
        let sub_url = data
            .pointer("/nav/sub")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::WbiUnavailable("GenWebTicket missing nav.sub".to_string()))?;

        let img_key = extract_key_stem(img_url)
            .ok_or_else(|| CoreError::WbiUnavailable("invalid nav.img stem".to_string()))?;
        let sub_key = extract_key_stem(sub_url)
            .ok_or_else(|| CoreError::WbiUnavailable("invalid nav.sub stem".to_string()))?;

        let created_at = data
            .get("created_at")
            .and_then(Value::as_u64)
            .unwrap_or(ts_sec);
        let ttl = data
            .get("ttl")
            .and_then(Value::as_u64)
            .filter(|&v| v > 0)
            .unwrap_or(DEFAULT_TICKET_TTL_SECS);
        let expires_at_ms = created_at.saturating_add(ttl).saturating_mul(1000);

        Ok(WbiKeys {
            img_key,
            sub_key,
            expires_at_ms,
        })
    }

    async fn fetch_via_nav(&self) -> Result<WbiKeys, CoreError> {
        let endpoint = format!("{}/x/web-interface/nav", self.api_base);
        let url = Url::parse(&endpoint).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;

        let resp = self
            .client
            .get(url.as_str())
            .header(REFERER, BILIBILI_REFERER)
            .header(ORIGIN, BILIBILI_ORIGIN)
            .send()
            .await?
            .error_for_status()?;
        let bytes = resp.bytes().await?;
        let json: Value = serde_json::from_slice(&bytes)?;

        // Guest /nav returns code -101 ("not logged in") alongside valid wbi_img keys.
        let img_key = json
            .pointer("/data/wbi_img/img_url")
            .and_then(Value::as_str)
            .and_then(extract_key_stem);
        let sub_key = json
            .pointer("/data/wbi_img/sub_url")
            .and_then(Value::as_str)
            .and_then(extract_key_stem);
        if let (Some(img_key), Some(sub_key)) = (img_key, sub_key) {
            return Ok(WbiKeys {
                img_key,
                sub_key,
                expires_at_ms: now_ms().saturating_add(NAV_TTL_MS),
            });
        }

        let code = json.get("code").and_then(Value::as_i64).unwrap_or(-1);
        if code != 0 {
            let message = json
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Err(CoreError::Api { code, message });
        }

        Err(CoreError::WbiUnavailable(
            "nav response missing wbi_img keys".to_string(),
        ))
    }
}
