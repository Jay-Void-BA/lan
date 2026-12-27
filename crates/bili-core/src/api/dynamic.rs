// Dynamic portal and feed client for Bilibili web-dynamic endpoints.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_i64,
    json_str, json_u64, non_empty_str, DEFAULT_API_BASE,
};
use crate::api::discover::normalize_cover_url;
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountSession;

/// Filter tabs supported by `/x/polymer/web-dynamic/v1/feed/all`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DynamicFeedFilter {
    #[default]
    All,
    Video,
    Article,
}

impl DynamicFeedFilter {
    /// Query value passed as `type` to the dynamic feed API.
    pub fn as_query_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Video => "video",
            Self::Article => "article",
        }
    }

    /// Chinese display label for the dynamic filter tab.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Video => "投稿视频",
            Self::Article => "专栏",
        }
    }
}

/// Following UP item rendered in the dynamic top avatar portal strip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicUpPortalItem {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub has_update: bool,
    pub is_live: bool,
    pub room_id: Option<u64>,
}

/// Author metadata attached to a single dynamic card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicAuthor {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub pub_time: String,
    pub pub_ts: i64,
    pub pub_action: String,
}

/// Single image attachment inside an image-post or opus dynamic card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicImage {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

/// Primary media payload inside a dynamic card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DynamicMedia {
    None,
    VideoArchive {
        bvid: String,
        aid: u64,
        title: String,
        cover: String,
        duration_text: String,
        stat_play: String,
        stat_danmaku: String,
    },
    Images(Vec<DynamicImage>),
    LiveRoom {
        room_id: u64,
        title: String,
        cover: String,
        live_status: u8,
    },
}

/// Engagement counters for a dynamic card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicStat {
    pub like: u64,
    pub comment: u64,
    pub forward: u64,
}

/// Normalized dynamic feed item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicCard {
    pub id_str: String,
    pub dynamic_type: String,
    pub author: DynamicAuthor,
    pub text: String,
    pub media: DynamicMedia,
    pub stat: DynamicStat,
}

/// Paginated response from the dynamic feed endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicFeedPage {
    pub items: Vec<DynamicCard>,
    pub offset: Option<String>,
    pub has_more: bool,
    pub update_baseline: Option<String>,
    pub update_num: u64,
}

/// HTTP client for Bilibili dynamic portal and feed streams.
#[derive(Clone)]
pub struct DynamicClient {
    client: reqwest::Client,
    base_url: String,
    fallback_buvid3: String,
}

impl DynamicClient {
    /// Creates a client pointing at the production `https://api.bilibili.com` host.
    pub fn new() -> Result<Self, BiliError> {
        Self::with_base_url(DEFAULT_API_BASE)
    }

    /// Creates a client with a custom base URL (e.g., an offline `wiremock` server).
    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, BiliError> {
        let client = build_api_reqwest_client()?;
        Ok(Self::with_client(client, base_url))
    }

    /// Creates a client reusing an existing `reqwest::Client`.
    pub fn with_client(client: reqwest::Client, base_url: impl Into<String>) -> Self {
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        }
    }

    /// Fetches the following UP avatar strip and currently live UPs from `/x/polymer/web-dynamic/v1/portal`.
    pub async fn fetch_portal(
        &self,
        session: Option<&AccountSession>,
    ) -> Result<Vec<DynamicUpPortalItem>, BiliError> {
        let url = format!("{}/x/polymer/web-dynamic/v1/portal", self.base_url);
        let json = get_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let mut live_by_mid: HashMap<u64, (Option<u64>, String, String)> = HashMap::new();
        let mut live_order: Vec<u64> = Vec::new();
        if let Some(live_items) = json
            .pointer("/data/live_users/items")
            .and_then(Value::as_array)
        {
            for item in live_items {
                let mid = item.get("mid").map_or(0, json_u64);
                if mid == 0 {
                    continue;
                }
                let room_id = item
                    .get("room_id")
                    .or_else(|| item.get("roomid"))
                    .map(json_u64)
                    .filter(|&id| id > 0);
                let uname = json_str(item.get("uname"));
                let face = normalize_cover_url(&json_str(item.get("face")));
                live_order.push(mid);
                live_by_mid.insert(mid, (room_id, uname, face));
            }
        }

        let mut items = Vec::new();
        let mut seen_mids = HashMap::new();

        if let Some(up_list) = json.pointer("/data/up_list").and_then(Value::as_array) {
            for item in up_list {
                let mid = item.get("mid").map_or(0, json_u64);
                if mid == 0 {
                    continue;
                }
                let live_info = live_by_mid.get(&mid);
                let direct_room = item
                    .get("room_id")
                    .or_else(|| item.get("roomid"))
                    .map(json_u64)
                    .filter(|&id| id > 0);
                let room_id = live_info.and_then(|(rid, _, _)| *rid).or(direct_room);
                let is_live = live_info.is_some()
                    || item.get("is_live").is_some_and(json_bool)
                    || room_id.is_some();

                seen_mids.insert(mid, true);
                items.push(DynamicUpPortalItem {
                    mid,
                    uname: json_str(item.get("uname")),
                    face: normalize_cover_url(&json_str(item.get("face"))),
                    has_update: item.get("has_update").is_some_and(json_bool),
                    is_live,
                    room_id,
                });
            }
        }

        for mid in live_order {
            if seen_mids.contains_key(&mid) {
                continue;
            }
            if let Some((room_id, uname, face)) = live_by_mid.remove(&mid) {
                items.push(DynamicUpPortalItem {
                    mid,
                    uname,
                    face,
                    has_update: true,
                    is_live: true,
                    room_id,
                });
            }
        }

        Ok(items)
    }

    /// Fetches a dynamic feed page from `/x/polymer/web-dynamic/v1/feed/all`.
    pub async fn fetch_feed(
        &self,
        session: Option<&AccountSession>,
        filter: DynamicFeedFilter,
        offset: Option<&str>,
        host_mid: Option<u64>,
    ) -> Result<DynamicFeedPage, BiliError> {
        let mut query_pairs = vec![("type", filter.as_query_str().to_string())];
        if let Some(off) = offset.map(str::trim).filter(|s| !s.is_empty()) {
            query_pairs.push(("offset", off.to_string()));
        }
        if let Some(mid) = host_mid.filter(|&m| m > 0) {
            query_pairs.push(("host_mid", mid.to_string()));
        }

        let url = format!(
            "{}/x/polymer/web-dynamic/v1/feed/all?{}",
            self.base_url,
            encode_query_pairs(&query_pairs)
        );
        let json = get_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let items = json
            .pointer("/data/items")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_dynamic_card).collect())
            .unwrap_or_default();

        let next_offset = non_empty_str(json.pointer("/data/offset"));
        let has_more = json.pointer("/data/has_more").is_some_and(json_bool);
        let update_baseline = non_empty_str(json.pointer("/data/update_baseline"));
        let update_num = json.pointer("/data/update_num").map_or(0, json_u64);

        Ok(DynamicFeedPage {
            items,
            offset: next_offset,
            has_more,
            update_baseline,
            update_num,
        })
    }
}

fn parse_dynamic_card(item: &Value) -> Option<DynamicCard> {
    let id_str = non_empty_str(item.get("id_str"))?;
    let dynamic_type = json_str(item.get("type"));

    let author_obj = item.pointer("/modules/module_author");
    let author = DynamicAuthor {
        mid: author_obj
            .and_then(|v| v.get("mid"))
            .map_or(0, json_u64),
        name: json_str(author_obj.and_then(|v| v.get("name"))),
        face: normalize_cover_url(&json_str(author_obj.and_then(|v| v.get("face")))),
        pub_time: json_str(author_obj.and_then(|v| v.get("pub_time"))),
        pub_ts: author_obj
            .and_then(|v| v.get("pub_ts"))
            .map_or(0, json_i64),
        pub_action: json_str(author_obj.and_then(|v| v.get("pub_action"))),
    };

    let desc_text = non_empty_str(item.pointer("/modules/module_dynamic/desc/text"))
        .or_else(|| non_empty_str(item.pointer("/modules/module_dynamic/major/opus/summary/text")))
        .unwrap_or_default();

    let media = parse_dynamic_media(item.pointer("/modules/module_dynamic/major"));

    let stat_obj = item.pointer("/modules/module_stat");
    let stat = DynamicStat {
        like: stat_obj
            .and_then(|v| v.pointer("/like/count"))
            .map_or(0, json_u64),
        comment: stat_obj
            .and_then(|v| v.pointer("/comment/count"))
            .map_or(0, json_u64),
        forward: stat_obj
            .and_then(|v| v.pointer("/forward/count"))
            .map_or(0, json_u64),
    };

    Some(DynamicCard {
        id_str,
        dynamic_type,
        author,
        text: desc_text,
        media,
        stat,
    })
}

fn parse_dynamic_media(major: Option<&Value>) -> DynamicMedia {
    let Some(major) = major else {
        return DynamicMedia::None;
    };

    let major_type = major.get("type").and_then(Value::as_str).unwrap_or("");
    match major_type {
        "MAJOR_TYPE_ARCHIVE" => parse_video_archive(major.get("archive")),
        "MAJOR_TYPE_DRAW" => parse_draw_images(major.pointer("/draw/items")),
        "MAJOR_TYPE_OPUS" => parse_opus_images(major.pointer("/opus/pics")),
        "MAJOR_TYPE_LIVE_RCMD" => parse_live_rcmd(major.pointer("/live_rcmd/content")),
        "MAJOR_TYPE_LIVE" => parse_live_major(major.get("live")),
        _ => {
            if let Some(archive) = major.get("archive") {
                parse_video_archive(Some(archive))
            } else if let Some(draw_items) = major.pointer("/draw/items") {
                parse_draw_images(Some(draw_items))
            } else if let Some(live_content) = major.pointer("/live_rcmd/content") {
                parse_live_rcmd(Some(live_content))
            } else {
                DynamicMedia::None
            }
        }
    }
}

fn parse_video_archive(archive: Option<&Value>) -> DynamicMedia {
    let Some(archive) = archive else {
        return DynamicMedia::None;
    };
    let bvid = json_str(archive.get("bvid"));
    let aid = archive.get("aid").map_or(0, json_u64);
    let title = json_str(archive.get("title"));
    if bvid.is_empty() && aid == 0 && title.is_empty() {
        return DynamicMedia::None;
    }
    DynamicMedia::VideoArchive {
        bvid,
        aid,
        title,
        cover: normalize_cover_url(&json_str(archive.get("cover"))),
        duration_text: json_str(archive.get("duration_text")),
        stat_play: json_str(archive.pointer("/stat/play")),
        stat_danmaku: json_str(archive.pointer("/stat/danmaku")),
    }
}

fn parse_draw_images(items: Option<&Value>) -> DynamicMedia {
    let Some(arr) = items.and_then(Value::as_array) else {
        return DynamicMedia::None;
    };
    let images: Vec<DynamicImage> = arr
        .iter()
        .filter_map(|img| {
            let src = non_empty_str(img.get("src").or_else(|| img.get("url")))?;
            Some(DynamicImage {
                url: normalize_cover_url(&src),
                width: img.get("width").map_or(0, json_u64).min(u64::from(u32::MAX)) as u32,
                height: img.get("height").map_or(0, json_u64).min(u64::from(u32::MAX)) as u32,
            })
        })
        .collect();
    if images.is_empty() {
        DynamicMedia::None
    } else {
        DynamicMedia::Images(images)
    }
}

fn parse_opus_images(pics: Option<&Value>) -> DynamicMedia {
    parse_draw_images(pics)
}

fn parse_live_rcmd(content: Option<&Value>) -> DynamicMedia {
    let Some(raw) = content.and_then(Value::as_str) else {
        return DynamicMedia::None;
    };
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return DynamicMedia::None;
    };
    let info = parsed.get("live_play_info").unwrap_or(&parsed);
    let room_id = info.get("room_id").map_or(0, json_u64);
    if room_id == 0 {
        return DynamicMedia::None;
    }
    DynamicMedia::LiveRoom {
        room_id,
        title: json_str(info.get("title")),
        cover: normalize_cover_url(&json_str(info.get("cover"))),
        live_status: info.get("live_status").map_or(0, json_u64).min(u64::from(u8::MAX)) as u8,
    }
}

fn parse_live_major(live: Option<&Value>) -> DynamicMedia {
    let Some(live) = live else {
        return DynamicMedia::None;
    };
    let room_id = live
        .get("id")
        .or_else(|| live.get("room_id"))
        .map_or(0, json_u64);
    if room_id == 0 {
        return DynamicMedia::None;
    }
    DynamicMedia::LiveRoom {
        room_id,
        title: json_str(live.get("title")),
        cover: normalize_cover_url(&json_str(live.get("cover"))),
        live_status: live
            .get("live_state")
            .or_else(|| live.get("live_status"))
            .map_or(0, json_u64)
            .min(u64::from(u8::MAX)) as u8,
    }
}
