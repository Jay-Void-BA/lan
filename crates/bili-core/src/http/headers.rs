// Ported from jay3-yy/BiliPai (BilibiliRequestHeaderPolicy.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::time::Duration;

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use uuid::Uuid;

use crate::error::CoreError;
use crate::session::types::CookieMap;

const BILIBILI_DOMAINS: [&str; 7] = [
    "bilibili.com",
    "bilibili.tv",
    "biliapi.net",
    "biliapi.com",
    "hdslb.com",
    "bilivideo.com",
    "bilivideo.cn",
];

const AURORA_EID_XOR_KEY: &[u8] = b"ad1va46a7lza";

pub const DEFAULT_WEB_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
pub const DART_PLAYURL_UA: &str = "Dart/3.6 (dart:io)";
pub const APP_KEY_ANDROID64: &str = "android64";
pub const AURORA_ZONE_SH001: &str = "sh001";
pub const BILIBILI_REFERER: &str = "https://www.bilibili.com/";
pub const BILIBILI_ORIGIN: &str = "https://www.bilibili.com";
pub const LIVE_REFERER: &str = "https://live.bilibili.com/";
pub const LIVE_ORIGIN: &str = "https://live.bilibili.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestHeaderProfile {
    WebApi,
    LiveApi,
    PlayUrl,
    ExClimbWuzhi,
}

pub fn is_bilibili_domain(host: &str) -> bool {
    let trimmed = host.trim().trim_end_matches('.');
    let bare = trimmed
        .split_once(':')
        .map_or(trimmed, |(hostname, _)| hostname)
        .to_ascii_lowercase();
    if bare.is_empty() {
        return false;
    }
    BILIBILI_DOMAINS.iter().any(|domain| {
        bare == *domain
            || bare
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.'))
    })
}

pub fn generate_buvid3() -> String {
    format!("{}infoc", Uuid::new_v4().to_string().to_uppercase())
}

pub fn build_guest_reqwest_client() -> Result<reqwest::Client, CoreError> {
    // Do not enable a global cookie store; cookies are attached strictly per request.
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(DEFAULT_WEB_UA)
        .build()
        .map_err(CoreError::from)
}

pub fn compute_aurora_eid(mid: u64) -> String {
    let mid_str = mid.to_string();
    let xored: Vec<u8> = mid_str
        .bytes()
        .enumerate()
        .map(|(idx, byte)| byte ^ AURORA_EID_XOR_KEY[idx % AURORA_EID_XOR_KEY.len()])
        .collect();
    STANDARD_NO_PAD.encode(xored)
}

pub fn rewrite_watch_history_form(form: &mut Vec<(String, String)>, cookies: &CookieMap, mid: u64) {
    if let Some(csrf) = cookies
        .get("bili_jct")
        .map(String::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        upsert_form_field(form, "csrf", csrf.to_string());
        if form.iter().any(|(k, _)| k == "csrf_token") {
            upsert_form_field(form, "csrf_token", csrf.to_string());
        }
    } else {
        form.retain(|(k, _)| k != "csrf" && k != "csrf_token");
    }

    if mid > 0 {
        upsert_form_field(form, "mid", mid.to_string());
    } else {
        form.retain(|(k, _)| k != "mid");
    }
}

fn upsert_form_field(form: &mut Vec<(String, String)>, key: &str, value: String) {
    let mut updated = false;
    form.retain_mut(|(k, v)| {
        if k == key {
            if !updated {
                *v = value.clone();
                updated = true;
                true
            } else {
                false
            }
        } else {
            true
        }
    });
    if !updated {
        form.push((key.to_string(), value));
    }
}

pub fn build_cookie_header(cookies: &CookieMap) -> String {
    cookies
        .iter()
        .filter(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty())
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn parse_set_cookie_updates(headers: &[String]) -> Vec<(String, Option<String>)> {
    let mut updates = Vec::new();
    for raw in headers {
        let mut parts = raw.split(';');
        let Some(first) = parts.next() else {
            continue;
        };
        let Some((raw_name, raw_value)) = first.split_once('=') else {
            continue;
        };
        let name = raw_name.trim();
        let value = raw_value.trim();
        if name.is_empty() {
            continue;
        }

        let mut expired = value.is_empty();
        for attr in parts {
            let trimmed = attr.trim();
            if let Some((_, attr_val)) = trimmed
                .split_once('=')
                .filter(|(attr_key, _)| attr_key.trim().eq_ignore_ascii_case("max-age"))
            {
                if attr_val
                    .trim()
                    .parse::<i64>()
                    .is_ok_and(|seconds| seconds <= 0)
                {
                    expired = true;
                }
            }
        }

        if expired {
            updates.push((name.to_string(), None));
        } else {
            updates.push((name.to_string(), Some(value.to_string())));
        }
    }
    updates
}

pub fn merge_cookie_updates(jar: &mut CookieMap, headers: &[String]) -> bool {
    let mut changed = false;
    for (name, maybe_value) in parse_set_cookie_updates(headers) {
        match maybe_value {
            Some(value) => {
                if jar.get(&name) != Some(&value) {
                    jar.insert(name, value);
                    changed = true;
                }
            }
            None => {
                if jar.remove(&name).is_some() {
                    changed = true;
                }
            }
        }
    }
    changed
}
