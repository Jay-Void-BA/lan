// Ported from jay3-yy/BiliPai (BilibiliRequestHeaderPolicy.kt, ApiClient.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

pub mod client;
pub mod headers;

pub use client::{BiliHttpClient, BiliHttpClientConfig};
pub use headers::{
    build_cookie_header, build_guest_reqwest_client, compute_aurora_eid, generate_buvid3,
    is_bilibili_domain, merge_cookie_updates, parse_set_cookie_updates, rewrite_watch_history_form,
    RequestHeaderProfile, APP_KEY_ANDROID64, AURORA_ZONE_SH001, BILIBILI_ORIGIN, BILIBILI_REFERER,
    DART_PLAYURL_UA, DEFAULT_WEB_UA, LIVE_ORIGIN, LIVE_REFERER,
};
