// Ported from jay3-yy/BiliPai (BilibiliRequestHeaderPolicy.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::time::Duration;

use uuid::Uuid;

use crate::error::CoreError;

const BILIBILI_DOMAINS: [&str; 7] = [
    "bilibili.com",
    "bilibili.tv",
    "biliapi.net",
    "biliapi.com",
    "hdslb.com",
    "bilivideo.com",
    "bilivideo.cn",
];

pub const DEFAULT_WEB_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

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
