// Library client: watch history, OGV bangumi follow/season detail, and favorites media lists.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_f64,
    json_i64, json_str, json_u64, non_empty_str, post_form_json, require_authenticated_session,
    require_csrf, DEFAULT_API_BASE,
};
use crate::api::discover::normalize_cover_url;
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountSession;

/// Single entry from Bilibili watch history cursor API.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub kid: String,
    pub title: String,
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub epid: u64,
    pub business: String,
    pub cover: String,
    pub author_name: String,
    pub author_mid: u64,
    pub progress_secs: i64,
    pub duration_secs: u64,
    pub view_at: i64,
    pub badge: String,
}

/// Paginated watch history cursor page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryPage {
    pub items: Vec<HistoryEntry>,
    pub cursor_max: u64,
    pub cursor_view_at: i64,
    pub has_more: bool,
}

/// Bangumi follow-list filter status (`All = 0`, `Want = 1`, `Watching = 2`, `Watched = 3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BangumiFollowStatus {
    #[default]
    All = 0,
    Want = 1,
    Watching = 2,
    Watched = 3,
}

impl BangumiFollowStatus {
    /// Returns the API numeric code for `follow_status`.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts an API integer code back into a `BangumiFollowStatus`.
    pub fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Want,
            2 => Self::Watching,
            3 => Self::Watched,
            _ => Self::All,
        }
    }

    /// Chinese display label for the follow status filter.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Want => "想看",
            Self::Watching => "在看",
            Self::Watched => "看过",
        }
    }
}

/// Single followed bangumi/OGV item from `/x/space/bangumi/follow/list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BangumiFollowItem {
    pub season_id: u64,
    pub media_id: u64,
    pub title: String,
    pub cover: String,
    pub badge: String,
    pub progress: String,
    pub total_count: i64,
    pub is_finish: bool,
    pub follow_status: BangumiFollowStatus,
    pub new_ep_index_show: String,
}

/// Paginated bangumi follow list page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BangumiFollowPage {
    pub items: Vec<BangumiFollowItem>,
    pub page: u32,
    pub page_size: u32,
    pub total: u64,
    pub has_more: bool,
}

/// Single OGV episode inside a season detail response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OgvEpisode {
    pub ep_id: u64,
    pub aid: u64,
    pub cid: u64,
    pub bvid: String,
    pub title: String,
    pub long_title: String,
    pub badge: String,
    pub duration_ms: u64,
}

/// Detailed OGV bangumi/cinema season metadata from `/pgc/view/web/season`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OgvSeasonDetail {
    pub season_id: u64,
    pub media_id: u64,
    pub title: String,
    pub cover: String,
    pub evaluate: String,
    pub badge: String,
    pub rating_score: Option<f64>,
    pub rating_count: u64,
    pub episodes: Vec<OgvEpisode>,
}

/// Single media item inside a favorite folder page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavMediaItem {
    pub id: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub duration_secs: u64,
    pub upper_mid: u64,
    pub upper_name: String,
    pub play_count: u64,
    pub fav_time: i64,
}

/// Paginated favorite folder media response from `/x/v3/fav/resource/list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavMediaPage {
    pub media_id: u64,
    pub folder_title: String,
    pub total_count: u64,
    pub has_more: bool,
    pub items: Vec<FavMediaItem>,
}

/// HTTP client for library endpoints (history, bangumi/OGV, favorites).
#[derive(Clone)]
pub struct LibraryClient {
    client: reqwest::Client,
    base_url: String,
    fallback_buvid3: String,
}

impl LibraryClient {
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
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        }
    }

    /// Fetches watch history via cursor pagination from `/x/web-interface/history/cursor`.
    pub async fn fetch_history(
        &self,
        session: &AccountSession,
        max: u64,
        view_at: i64,
        ps: u32,
    ) -> Result<HistoryPage, BiliError> {
        require_authenticated_session(session)?;
        let capped_ps = ps.clamp(1, 30);
        let query = encode_query_pairs(&[
            ("max", max.to_string()),
            ("view_at", view_at.to_string()),
            ("ps", capped_ps.to_string()),
        ]);
        let url = format!("{}/x/web-interface/history/cursor?{query}", self.base_url);
        let json = get_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let items: Vec<HistoryEntry> = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_history_entry).collect())
            .unwrap_or_default();

        let cursor_max = json.pointer("/data/cursor/max").map_or(0, json_u64);
        let cursor_view_at = json.pointer("/data/cursor/view_at").map_or(0, json_i64);
        let has_more = !items.is_empty() && (cursor_max > 0 || cursor_view_at > 0);

        Ok(HistoryPage {
            items,
            cursor_max,
            cursor_view_at,
            has_more,
        })
    }

    /// Deletes a single watch history item (`kid`, e.g. `archive_170001`) via `/x/v2/history/delete`.
    pub async fn delete_history_item(
        &self,
        session: &AccountSession,
        kid: &str,
    ) -> Result<(), BiliError> {
        let csrf = require_csrf(session)?;
        let trimmed = kid.trim();
        if trimmed.is_empty() {
            return Err(BiliError::InvalidInput(
                "history kid cannot be empty".to_string(),
            ));
        }
        let url = format!("{}/x/v2/history/delete", self.base_url);
        let form = [
            ("kid".to_string(), trimmed.to_string()),
            ("csrf".to_string(), csrf.to_string()),
        ];
        let json = post_form_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
            &form,
        )
        .await?;
        check_api_code(&json)
    }

    /// Clears the authenticated user's entire watch history via `/x/v2/history/clear`.
    pub async fn clear_history(&self, session: &AccountSession) -> Result<(), BiliError> {
        let csrf = require_csrf(session)?;
        let url = format!("{}/x/v2/history/clear", self.base_url);
        let form = [("csrf".to_string(), csrf.to_string())];
        let json = post_form_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
            &form,
        )
        .await?;
        check_api_code(&json)
    }

    /// Fetches the user's followed bangumi list from `/x/space/bangumi/follow/list`.
    pub async fn fetch_bangumi_follow(
        &self,
        session: &AccountSession,
        vmid: u64,
        follow_status: BangumiFollowStatus,
        pn: u32,
        ps: u32,
    ) -> Result<BangumiFollowPage, BiliError> {
        require_authenticated_session(session)?;
        if vmid == 0 {
            return Err(BiliError::InvalidInput("vmid must be non-zero".to_string()));
        }
        let page = pn.max(1);
        let page_size = ps.clamp(1, 30);
        let query = encode_query_pairs(&[
            ("type", "1".to_string()),
            ("vmid", vmid.to_string()),
            ("follow_status", follow_status.as_u8().to_string()),
            ("pn", page.to_string()),
            ("ps", page_size.to_string()),
        ]);
        let url = format!("{}/x/space/bangumi/follow/list?{query}", self.base_url);
        let json = get_json(
            &self.client,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let items: Vec<BangumiFollowItem> = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_bangumi_follow_item).collect())
            .unwrap_or_default();
        let resp_pn = json
            .pointer("/data/pn")
            .map(json_u64)
            .filter(|&v| v > 0)
            .unwrap_or(u64::from(page))
            .min(u64::from(u32::MAX)) as u32;
        let resp_ps = json
            .pointer("/data/ps")
            .map(json_u64)
            .filter(|&v| v > 0)
            .unwrap_or(u64::from(page_size))
            .min(u64::from(u32::MAX)) as u32;
        let total = json.pointer("/data/total").map_or(0, json_u64);
        let has_more = u64::from(resp_pn).saturating_mul(u64::from(resp_ps)) < total;

        Ok(BangumiFollowPage {
            items,
            page: resp_pn,
            page_size: resp_ps,
            total,
            has_more,
        })
    }

    /// Fetches OGV season detail and episodes from `/pgc/view/web/season`.
    pub async fn fetch_ogv_season(
        &self,
        session: Option<&AccountSession>,
        season_id: u64,
    ) -> Result<OgvSeasonDetail, BiliError> {
        if season_id == 0 {
            return Err(BiliError::InvalidInput(
                "season_id must be non-zero".to_string(),
            ));
        }
        let url = format!(
            "{}/pgc/view/web/season?season_id={season_id}",
            self.base_url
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

        let root = json
            .get("result")
            .or_else(|| json.get("data"))
            .ok_or_else(|| BiliError::Api {
                code: -1,
                message: "OGV season response missing result object".to_string(),
            })?;

        let episodes = root
            .get("episodes")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_ogv_episode).collect())
            .unwrap_or_default();

        let rating_score = root.pointer("/rating/score").and_then(json_f64);
        let rating_count = root.pointer("/rating/count").map_or(0, json_u64);

        Ok(OgvSeasonDetail {
            season_id: root
                .get("season_id")
                .map(json_u64)
                .filter(|&id| id > 0)
                .unwrap_or(season_id),
            media_id: root.get("media_id").map_or(0, json_u64),
            title: json_str(root.get("title")),
            cover: normalize_cover_url(&json_str(root.get("cover"))),
            evaluate: json_str(root.get("evaluate")),
            badge: json_str(root.get("badge")),
            rating_score,
            rating_count,
            episodes,
        })
    }

    /// Fetches videos/resources inside a favorite folder from `/x/v3/fav/resource/list`.
    pub async fn fetch_fav_media(
        &self,
        session: Option<&AccountSession>,
        media_id: u64,
        pn: u32,
        ps: u32,
    ) -> Result<FavMediaPage, BiliError> {
        if media_id == 0 {
            return Err(BiliError::InvalidInput(
                "media_id must be non-zero".to_string(),
            ));
        }
        let page = pn.max(1);
        let page_size = ps.clamp(1, 20);
        let query = encode_query_pairs(&[
            ("media_id", media_id.to_string()),
            ("pn", page.to_string()),
            ("ps", page_size.to_string()),
            ("platform", "web".to_string()),
        ]);
        let url = format!("{}/x/v3/fav/resource/list?{query}", self.base_url);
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
            .pointer("/data/medias")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_fav_media_item).collect())
            .unwrap_or_default();

        let resolved_id = json
            .pointer("/data/info/id")
            .map(json_u64)
            .filter(|&id| id > 0)
            .unwrap_or(media_id);
        let folder_title = json_str(json.pointer("/data/info/title"));
        let total_count = json.pointer("/data/info/media_count").map_or(0, json_u64);
        let has_more = json.pointer("/data/has_more").is_some_and(json_bool);

        Ok(FavMediaPage {
            media_id: resolved_id,
            folder_title,
            total_count,
            has_more,
            items,
        })
    }
}

fn parse_history_entry(item: &Value) -> Option<HistoryEntry> {
    let title = json_str(item.get("title"));
    let history_obj = item.get("history");
    let oid = history_obj
        .and_then(|h| h.get("oid"))
        .or_else(|| item.get("aid"))
        .map_or(0, json_u64);
    let bvid = json_str(
        history_obj
            .and_then(|h| h.get("bvid"))
            .or_else(|| item.get("bvid")),
    );
    let cid = history_obj
        .and_then(|h| h.get("cid"))
        .or_else(|| item.get("cid"))
        .map_or(0, json_u64);
    let epid = history_obj
        .and_then(|h| h.get("epid"))
        .or_else(|| item.get("epid"))
        .map_or(0, json_u64);
    let business = non_empty_str(history_obj.and_then(|h| h.get("business")))
        .or_else(|| non_empty_str(item.get("business")))
        .unwrap_or_else(|| "archive".to_string());

    if title.is_empty() && oid == 0 && bvid.is_empty() {
        return None;
    }

    let kid = non_empty_str(item.get("kid")).unwrap_or_else(|| format!("{business}_{oid}"));
    let raw_cover = non_empty_str(item.get("cover"))
        .or_else(|| non_empty_str(item.pointer("/covers/0")))
        .unwrap_or_default();

    Some(HistoryEntry {
        kid,
        title,
        bvid,
        aid: oid,
        cid,
        epid,
        business,
        cover: normalize_cover_url(&raw_cover),
        author_name: json_str(item.get("author_name")),
        author_mid: item.get("author_mid").map_or(0, json_u64),
        progress_secs: item.get("progress").map_or(0, json_i64),
        duration_secs: item.get("duration").map_or(0, json_u64),
        view_at: item.get("view_at").map_or(0, json_i64),
        badge: json_str(item.get("badge")),
    })
}

fn parse_bangumi_follow_item(item: &Value) -> Option<BangumiFollowItem> {
    let season_id = item.get("season_id").map_or(0, json_u64);
    if season_id == 0 {
        return None;
    }
    let status_u8 = item
        .get("follow_status")
        .map_or(0, json_u64)
        .min(u64::from(u8::MAX)) as u8;
    Some(BangumiFollowItem {
        season_id,
        media_id: item.get("media_id").map_or(0, json_u64),
        title: json_str(item.get("title")),
        cover: normalize_cover_url(&json_str(item.get("cover"))),
        badge: json_str(item.get("badge")),
        progress: json_str(item.get("progress")),
        total_count: item.get("total_count").map_or(0, json_i64),
        is_finish: item.get("is_finish").is_some_and(json_bool),
        follow_status: BangumiFollowStatus::from_u8(status_u8),
        new_ep_index_show: json_str(item.pointer("/new_ep/index_show")),
    })
}

fn parse_ogv_episode(item: &Value) -> Option<OgvEpisode> {
    let ep_id = item
        .get("id")
        .or_else(|| item.get("ep_id"))
        .map_or(0, json_u64);
    let cid = item.get("cid").map_or(0, json_u64);
    if ep_id == 0 && cid == 0 {
        return None;
    }
    Some(OgvEpisode {
        ep_id,
        aid: item.get("aid").map_or(0, json_u64),
        cid,
        bvid: json_str(item.get("bvid")),
        title: json_str(item.get("title")),
        long_title: json_str(item.get("long_title")),
        badge: json_str(item.get("badge")),
        duration_ms: item.get("duration").map_or(0, json_u64),
    })
}

fn parse_fav_media_item(item: &Value) -> Option<FavMediaItem> {
    let id = item.get("id").map_or(0, json_u64);
    let bvid = json_str(item.get("bvid").or_else(|| item.get("bv_id")));
    if id == 0 && bvid.is_empty() {
        return None;
    }
    Some(FavMediaItem {
        id,
        bvid,
        title: json_str(item.get("title")),
        cover: normalize_cover_url(&json_str(item.get("cover"))),
        duration_secs: item.get("duration").map_or(0, json_u64),
        upper_mid: item.pointer("/upper/mid").map_or(0, json_u64),
        upper_name: json_str(item.pointer("/upper/name")),
        play_count: item.pointer("/cnt_info/play").map_or(0, json_u64),
        fav_time: item.get("fav_time").map_or(0, json_i64),
    })
}
