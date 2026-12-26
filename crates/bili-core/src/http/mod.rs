// Ported from jay3-yy/BiliPai (BilibiliRequestHeaderPolicy.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

pub mod headers;

pub use headers::{
    build_guest_reqwest_client, generate_buvid3, is_bilibili_domain, DEFAULT_WEB_UA,
};
