// Space client: UP-space account metadata, relation stats, archives, dynamics, and seasons/series.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_i64,
    json_str, json_u64, non_empty_str, DEFAULT_API_BASE,
};
use crate::api::discover::normalize_cover_url;
use crate::auth::wbi::{encode_rfc3986, now_sec, wbi_sign, WbiKeyManager, WbiSignOptions};
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};

/// Sort order for the space archive search endpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpaceSort {
    /// Order by publish date (default).
    #[default]
    Pubdate,
    /// Order by play count.
    Click,
    /// Order by favorite/stow count.
    Stow,
}

impl SpaceSort {
    /// Query value passed as `order` to the archive search API.
    pub fn as_query_str(self) -> &'static str {
        match self {
            Self::Pubdate => "pubdate",
            Self::Click => "click",
            Self::Stow => "stow",
        }
    }
}

/// UP account profile from `/x/space/wbi/acc/info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceAccountInfo {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub sign: String,
    pub level: u64,
    pub sex: String,
    pub official_title: String,
    pub fans_badge: String,
    pub live_room_id: u64,
    pub live_title: String,
    pub live_status: i64,
    pub is_followed: bool,
}

/// Follow counters from `/x/relation/stat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceRelationStat {
    pub mid: u64,
    pub following: u64,
    pub follower: u64,
    pub whisper: u64,
    pub black: u64,
}

/// Single archive row from the space archive search endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceArchiveItem {
    pub bvid: String,
    pub aid: u64,
    pub title: String,
    pub pic: String,
    pub author: String,
    pub mid: u64,
    pub length: String,
    pub play: u64,
    pub comment: u64,
    pub created: i64,
    pub description: String,
    pub is_union_video: bool,
    pub is_charge_video: bool,
}

/// Paginated space archive search result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceArchivePage {
    pub items: Vec<SpaceArchiveItem>,
    pub page: u32,
    pub page_size: u32,
    pub total: u64,
}

/// Normalized single item from the space dynamic feed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceDynamicItem {
    pub id_str: String,
    pub item_type: String,
    pub author_name: String,
    pub author_mid: u64,
    pub author_face: String,
    pub pub_text: String,
    pub pub_ts: i64,
    pub text: String,
    pub bvid: String,
    pub archive_title: String,
    pub archive_cover: String,
}

/// Paginated space dynamic feed response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceDynamicPage {
    pub items: Vec<SpaceDynamicItem>,
    pub offset: Option<String>,
    pub has_more: bool,
}

/// One season or series entry from the space seasons/series list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceSeasonSeriesItem {
    pub id: u64,
    pub name: String,
    pub cover: String,
    pub total: u64,
    pub is_season: bool,
    pub desc: String,
    pub recent_bvids: Vec<String>,
}

/// HTTP client for UP space endpoints (account info, relations, archives, dynamics, seasons).
#[derive(Clone)]
pub struct SpaceClient {
    client: reqwest::Client,
    base_url: String,
    fallback_buvid3: String,
    wbi: Arc<WbiKeyManager>,
}

impl SpaceClient {
    /// Creates a client pointing at `https://api.bilibili.com`.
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
        let base_url = base_url.into().trim_end_matches('/').to_string();
        Self {
            fallback_buvid3: generate_buvid3(),
            wbi: Arc::new(WbiKeyManager::new(base_url.clone(), client.clone())),
            client,
            base_url,
        }
    }

    async fn get(&self, path: &str) -> Result<Value, BiliError> {
        let url = format!("{}{}", self.base_url, path);
        get_json(&self.client, &url, BILIBILI_REFERER, BILIBILI_ORIGIN, None, &self.fallback_buvid3).await
    }

    /// Fetches UP account metadata from `/x/space/wbi/acc/info` (WBI signed).
    pub async fn fetch_account_info(&self, mid: u64) -> Result<SpaceAccountInfo, BiliError> {
        if mid == 0 {
            return Err(BiliError::InvalidInput("mid must be non-zero".to_string()));
        }
        let mut params = BTreeMap::new();
        params.insert("mid".to_string(), mid.to_string());
        let signed = wbi_sign(params, &self.wbi.get_keys(None, false).await?, now_sec(), WbiSignOptions::default());
        let json = self.get(&format!("/x/space/wbi/acc/info?{}", encode_signed_query(&signed))).await?;
        check_api_code(&json)?;
        let data = json.get("data").ok_or_else(|| BiliError::Api {
            code: -1,
            message: "account info response missing data".to_string(),
        })?;
        Ok(parse_account_info(data, mid))
    }

    /// Fetches follow counters from `/x/relation/stat`.
    pub async fn fetch_relation_stat(&self, mid: u64) -> Result<SpaceRelationStat, BiliError> {
        if mid == 0 {
            return Err(BiliError::InvalidInput("mid must be non-zero".to_string()));
        }
        let json = self.get(&format!("/x/relation/stat?vmid={mid}")).await?;
        check_api_code(&json)?;
        let data = json.get("data").ok_or_else(|| BiliError::Api {
            code: -1,
            message: "relation stat response missing data".to_string(),
        })?;
        Ok(SpaceRelationStat {
            mid: data.get("mid").map_or(mid, json_u64),
            following: data.get("following").map_or(0, json_u64),
            follower: data.get("follower").map_or(0, json_u64),
            whisper: data.get("whisper").map_or(0, json_u64),
            black: data.get("black").map_or(0, json_u64),
        })
    }

    /// Fetches a page of a UP's archives from `/x/space/wbi/arc/search` (WBI signed).
    pub async fn fetch_archives(
        &self,
        mid: u64,
        sort: SpaceSort,
        keyword: Option<&str>,
        pn: u32,
        ps: u32,
    ) -> Result<SpaceArchivePage, BiliError> {
        if mid == 0 {
            return Err(BiliError::InvalidInput("mid must be non-zero".to_string()));
        }
        let page = pn.max(1);
        let page_size = ps.clamp(1, 30);
        let mut params = BTreeMap::new();
        params.insert("mid".to_string(), mid.to_string());
        params.insert("order".to_string(), sort.as_query_str().to_string());
        params.insert("pn".to_string(), page.to_string());
        params.insert("ps".to_string(), page_size.to_string());
        if let Some(word) = keyword.map(str::trim).filter(|s| !s.is_empty()) {
            params.insert("keyword".to_string(), word.to_string());
        }
        let signed = wbi_sign(params, &self.wbi.get_keys(None, false).await?, now_sec(), WbiSignOptions::default());
        let json = self.get(&format!("/x/space/wbi/arc/search?{}", encode_signed_query(&signed))).await?;
        check_api_code(&json)?;
        let items: Vec<SpaceArchiveItem> = json
            .pointer("/data/list/vlist")
            .or_else(|| json.pointer("/data/list"))
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_archive_item).collect())
            .unwrap_or_default();
        let total = json
            .pointer("/data/page/count")
            .or_else(|| json.pointer("/data/count"))
            .or_else(|| json.pointer("/data/total"))
            .map_or(0, json_u64);
        let resp_page = json
            .pointer("/data/page/pn")
            .or_else(|| json.pointer("/data/pn"))
            .map(json_u64)
            .filter(|&v| v > 0)
            .unwrap_or(u64::from(page))
            .min(u64::from(u32::MAX)) as u32;
        let resp_ps = json
            .pointer("/data/page/ps")
            .or_else(|| json.pointer("/data/ps"))
            .map(json_u64)
            .filter(|&v| v > 0)
            .unwrap_or(u64::from(page_size))
            .min(u64::from(u32::MAX)) as u32;
        Ok(SpaceArchivePage {
            items,
            page: resp_page,
            page_size: resp_ps,
            total,
        })
    }

    /// Fetches a page of a UP's dynamics from `/x/polymer/web-dynamic/v1/feed/space`.
    pub async fn fetch_dynamics(
        &self,
        host_mid: u64,
        offset: Option<&str>,
    ) -> Result<SpaceDynamicPage, BiliError> {
        if host_mid == 0 {
            return Err(BiliError::InvalidInput("host_mid must be non-zero".to_string()));
        }
        let mut pairs = vec![("host_mid", host_mid.to_string())];
        if let Some(off) = offset.map(str::trim).filter(|s| !s.is_empty()) {
            pairs.push(("offset", off.to_string()));
        }
        let json = self
            .get(&format!(
                "/x/polymer/web-dynamic/v1/feed/space?{}",
                encode_query_pairs(&pairs)
            ))
            .await?;
        check_api_code(&json)?;
        let items = json
            .pointer("/data/items")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_dynamic_item).collect())
            .unwrap_or_default();
        Ok(SpaceDynamicPage {
            items,
            offset: non_empty_str(json.pointer("/data/offset")),
            has_more: json.pointer("/data/has_more").is_some_and(json_bool),
        })
    }

    /// Fetches a page of a UP's seasons/series from `/x/polymer/web-space/seasons_series_list`.
    pub async fn fetch_seasons_series(
        &self,
        mid: u64,
        page_num: u32,
        page_size: u32,
    ) -> Result<Vec<SpaceSeasonSeriesItem>, BiliError> {
        if mid == 0 {
            return Err(BiliError::InvalidInput("mid must be non-zero".to_string()));
        }
        let query = encode_query_pairs(&[
            ("mid", mid.to_string()),
            ("page_num", page_num.max(1).to_string()),
            ("page_size", page_size.clamp(1, 30).to_string()),
        ]);
        let json = self
            .get(&format!("/x/polymer/web-space/seasons_series_list?{query}"))
            .await?;
        check_api_code(&json)?;
        if let Some(arr) = json.pointer("/data/list").and_then(Value::as_array) {
            return Ok(arr
                .iter()
                .filter_map(|item| parse_season_series_item(item, true))
                .collect());
        }
        let mut items = Vec::new();
        if let Some(seasons) = json
            .pointer("/data/items_lists/seasons_list")
            .and_then(Value::as_array)
        {
            items.extend(
                seasons
                    .iter()
                    .filter_map(|item| parse_season_series_item(item, true)),
            );
        }
        if let Some(series) = json
            .pointer("/data/items_lists/series_list")
            .and_then(Value::as_array)
        {
            items.extend(
                series
                    .iter()
                    .filter_map(|item| parse_season_series_item(item, false)),
            );
        }
        Ok(items)
    }
}

fn encode_signed_query(params: &BTreeMap<String, String>) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_account_info(data: &Value, fallback_mid: u64) -> SpaceAccountInfo {
    let live_room_id = data
        .pointer("/live_room/roomid")
        .or_else(|| data.pointer("/live_room/room_id"))
        .map(json_u64)
        .filter(|&id| id > 0)
        .unwrap_or(0);
    SpaceAccountInfo {
        mid: data.get("mid").map_or(fallback_mid, json_u64),
        name: json_str(data.get("name")),
        face: normalize_cover_url(&json_str(data.get("face"))),
        sign: json_str(data.get("sign")),
        level: data.get("level").map_or(0, json_u64),
        sex: json_str(data.get("sex")),
        official_title: json_str(
            data.get("official_title")
                .or_else(|| data.pointer("/official/title")),
        ),
        fans_badge: json_str(data.get("fans_badge")),
        live_room_id,
        live_title: json_str(data.pointer("/live_room/title")),
        live_status: data
            .get("live_status")
            .or_else(|| data.pointer("/live_room/liveStatus"))
            .map_or(0, json_i64),
        is_followed: data.get("is_followed").is_some_and(json_bool)
            || data.get("follow_status").map_or(0, json_u64) == 1,
    }
}

fn parse_archive_item(item: &Value) -> Option<SpaceArchiveItem> {
    let bvid = non_empty_str(item.get("bvid"))?;
    Some(SpaceArchiveItem {
        bvid,
        aid: item.get("aid").map_or(0, json_u64),
        title: json_str(item.get("title")),
        pic: normalize_cover_url(&json_str(item.get("pic"))),
        author: json_str(item.get("author")),
        mid: item.get("mid").map_or(0, json_u64),
        length: json_str(item.get("length")),
        play: item.get("play").map_or(0, json_u64),
        comment: item.get("comment").map_or(0, json_u64),
        created: item.get("created").map_or(0, json_i64),
        description: json_str(item.get("description")),
        is_union_video: item.get("is_union_video").is_some_and(json_bool),
        is_charge_video: item.get("is_charge_video").is_some_and(json_bool),
    })
}

fn parse_dynamic_item(item: &Value) -> Option<SpaceDynamicItem> {
    let id_str = non_empty_str(item.get("id_str"))?;
    let author = item.pointer("/modules/module_author");
    let archive = item.pointer("/modules/module_dynamic/major/archive");
    Some(SpaceDynamicItem {
        id_str,
        item_type: json_str(item.get("type")),
        author_name: json_str(author.and_then(|v| v.get("name"))),
        author_mid: author.and_then(|v| v.get("mid")).map_or(0, json_u64),
        author_face: normalize_cover_url(&json_str(author.and_then(|v| v.get("face")))),
        pub_text: json_str(author.and_then(|v| v.get("pub_action"))),
        pub_ts: author.and_then(|v| v.get("pub_ts")).map_or(0, json_i64),
        text: non_empty_str(item.pointer("/modules/module_dynamic/desc/text"))
            .or_else(|| non_empty_str(item.pointer("/modules/module_dynamic/major/opus/summary/text")))
            .unwrap_or_default(),
        bvid: json_str(archive.and_then(|v| v.get("bvid"))),
        archive_title: json_str(archive.and_then(|v| v.get("title"))),
        archive_cover: normalize_cover_url(&json_str(archive.and_then(|v| v.get("cover")))),
    })
}

fn parse_season_series_item(item: &Value, default_is_season: bool) -> Option<SpaceSeasonSeriesItem> {
    let meta = item.get("meta").unwrap_or(item);
    let id = meta
        .get("id")
        .or_else(|| meta.get("season_id"))
        .or_else(|| meta.get("series_id"))
        .map_or(0, json_u64);
    if id == 0 {
        return None;
    }
    let recent_bvids = item
        .pointer("/recent_bvids")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| non_empty_str(Some(v)))
                .collect::<Vec<_>>()
        })
        .or_else(|| {
            item.get("archives").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(|entry| non_empty_str(entry.get("bvid")))
                    .collect::<Vec<_>>()
            })
        })
        .unwrap_or_default();
    Some(SpaceSeasonSeriesItem {
        id,
        name: json_str(meta.get("name")),
        cover: normalize_cover_url(&json_str(meta.get("cover"))),
        total: meta.get("total").map_or(0, json_u64),
        is_season: item
            .get("is_season")
            .map_or(default_is_season, json_bool),
        desc: json_str(meta.get("desc").or_else(|| meta.get("description"))),
        recent_bvids,
    })
}
