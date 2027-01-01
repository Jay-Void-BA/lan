// Slice 8 daily-driver ecosystem APIs: watchlater, relation lists (followings/followers/blacks/tags),
// multi-tab typed search with sort/duration filters, related archives, UGC seasons, popular rankings,
// rich comment metadata, and BV share formatting.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_i64,
    json_str, json_u64, non_empty_str, post_form_json, require_authenticated_session,
    require_csrf, DEFAULT_API_BASE,
};
use crate::api::discover::{normalize_cover_url, FeedCard};
use crate::api::search::strip_highlight_tags;
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountSession;

// ==================== Watch Later (稍后再看) ====================

/// Single item from `/x/v2/history/toview`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchLaterItem {
    pub aid: u64,
    pub bvid: String,
    pub cid: u64,
    pub title: String,
    pub pic: String,
    pub owner_mid: u64,
    pub owner_name: String,
    pub duration_secs: u64,
    pub progress_secs: i64,
    pub view: u64,
    pub danmaku: u64,
    pub add_at: i64,
}

/// Offline-testable client for Bilibili Watch Later endpoints.
#[derive(Clone)]
pub struct WatchLaterClient {
    http: reqwest::Client,
    api_base: String,
    fallback_buvid3: String,
}

impl WatchLaterClient {
    pub fn new() -> Result<Self, BiliError> {
        Self::with_api_base(DEFAULT_API_BASE)
    }

    pub fn with_api_base(api_base: impl Into<String>) -> Result<Self, BiliError> {
        Ok(Self {
            http: build_api_reqwest_client()?,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        })
    }

    pub async fn fetch_list(&self, session: &AccountSession) -> Result<Vec<WatchLaterItem>, BiliError> {
        require_authenticated_session(session)?;
        let url = format!("{}/x/v2/history/toview", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_watchlater_item).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub async fn add(&self, session: &AccountSession, bvid: &str) -> Result<(), BiliError> {
        require_authenticated_session(session)?;
        let csrf = require_csrf(session)?;
        let url = format!("{}/x/v2/history/toview/add", self.api_base);
        let form = vec![
            ("bvid".to_string(), bvid.trim().to_string()),
            ("csrf".to_string(), csrf.to_string()),
        ];
        let json = post_form_json(
            &self.http,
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

    pub async fn remove(&self, session: &AccountSession, aid: u64) -> Result<(), BiliError> {
        require_authenticated_session(session)?;
        let csrf = require_csrf(session)?;
        let url = format!("{}/x/v2/history/toview/del", self.api_base);
        let form = vec![
            ("aid".to_string(), aid.to_string()),
            ("csrf".to_string(), csrf.to_string()),
        ];
        let json = post_form_json(
            &self.http,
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

    pub async fn clear(&self, session: &AccountSession) -> Result<(), BiliError> {
        require_authenticated_session(session)?;
        let csrf = require_csrf(session)?;
        let url = format!("{}/x/v2/history/toview/clear", self.api_base);
        let form = vec![("csrf".to_string(), csrf.to_string())];
        let json = post_form_json(
            &self.http,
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
}

fn parse_watchlater_item(v: &Value) -> Option<WatchLaterItem> {
    let bvid = non_empty_str(v.get("bvid"))?;
    Some(WatchLaterItem {
        aid: v.get("aid").map(json_u64).unwrap_or(0),
        bvid,
        cid: v.get("cid").map(json_u64).unwrap_or(0),
        title: json_str(v.get("title")),
        pic: normalize_cover_url(&json_str(v.get("pic"))),
        owner_mid: v.pointer("/owner/mid").map(json_u64).unwrap_or(0),
        owner_name: json_str(v.pointer("/owner/name")),
        duration_secs: v.get("duration").map(json_u64).unwrap_or(0),
        progress_secs: v.get("progress").map(json_i64).unwrap_or(0),
        view: v.pointer("/stat/view").map(json_u64).unwrap_or(0),
        danmaku: v.pointer("/stat/danmaku").map(json_u64).unwrap_or(0),
        add_at: v.get("add_at").map(json_i64).unwrap_or(0),
    })
}

// ==================== Relations (关注 / 粉丝 / 黑名单 / 分组) ====================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationUserItem {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub sign: String,
    pub attribute: i64,
    pub mtime: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationTagItem {
    pub tag_id: i64,
    pub name: String,
    pub count: u64,
    pub tip: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationUserPage {
    pub items: Vec<RelationUserItem>,
    pub total: u64,
}

#[derive(Clone)]
pub struct RelationListClient {
    http: reqwest::Client,
    api_base: String,
    fallback_buvid3: String,
}

impl RelationListClient {
    pub fn new() -> Result<Self, BiliError> {
        Self::with_api_base(DEFAULT_API_BASE)
    }

    pub fn with_api_base(api_base: impl Into<String>) -> Result<Self, BiliError> {
        Ok(Self {
            http: build_api_reqwest_client()?,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        })
    }

    pub async fn fetch_followings(
        &self,
        session: &AccountSession,
        vmid: u64,
        pn: u32,
        ps: u32,
    ) -> Result<RelationUserPage, BiliError> {
        self.fetch_relation_page(session, "/x/relation/followings", vmid, pn, ps)
            .await
    }

    pub async fn fetch_followers(
        &self,
        session: &AccountSession,
        vmid: u64,
        pn: u32,
        ps: u32,
    ) -> Result<RelationUserPage, BiliError> {
        self.fetch_relation_page(session, "/x/relation/followers", vmid, pn, ps)
            .await
    }

    pub async fn fetch_blacks(
        &self,
        session: &AccountSession,
        pn: u32,
        ps: u32,
    ) -> Result<RelationUserPage, BiliError> {
        require_authenticated_session(session)?;
        let query = encode_query_pairs(&[
            ("pn", pn.max(1).to_string()),
            ("ps", ps.clamp(1, 50).to_string()),
        ]);
        let url = format!("{}/x/relation/blacks?{query}", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        Ok(parse_relation_user_page(&json))
    }

    pub async fn fetch_tags(
        &self,
        session: &AccountSession,
    ) -> Result<Vec<RelationTagItem>, BiliError> {
        require_authenticated_session(session)?;
        let url = format!("{}/x/relation/tags", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .get("data")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|t| RelationTagItem {
                        tag_id: t.get("tagid").map(json_i64).unwrap_or(0),
                        name: json_str(t.get("name")),
                        count: t.get("count").map(json_u64).unwrap_or(0),
                        tip: json_str(t.get("tip")),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(items)
    }

    async fn fetch_relation_page(
        &self,
        session: &AccountSession,
        path: &str,
        vmid: u64,
        pn: u32,
        ps: u32,
    ) -> Result<RelationUserPage, BiliError> {
        require_authenticated_session(session)?;
        let query = encode_query_pairs(&[
            ("vmid", vmid.to_string()),
            ("pn", pn.max(1).to_string()),
            ("ps", ps.clamp(1, 50).to_string()),
        ]);
        let url = format!("{}{path}?{query}", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            Some(session),
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        Ok(parse_relation_user_page(&json))
    }
}

fn parse_relation_user_page(json: &Value) -> RelationUserPage {
    let items: Vec<RelationUserItem> = json
        .pointer("/data/list")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|u| {
                    let mid = u.get("mid").map(json_u64).unwrap_or(0);
                    if mid == 0 {
                        return None;
                    }
                    Some(RelationUserItem {
                        mid,
                        uname: json_str(u.get("uname")),
                        face: normalize_cover_url(&json_str(u.get("face"))),
                        sign: json_str(u.get("sign")),
                        attribute: u.get("attribute").map(json_i64).unwrap_or(0),
                        mtime: u.get("mtime").map(json_i64).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let total = json
        .pointer("/data/total")
        .map(json_u64)
        .unwrap_or(items.len() as u64);
    RelationUserPage { items, total }
}

// ==================== Multi-tab Search (视频 / UP / 番剧 / 直播) ====================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MultiSearchType {
    #[default]
    Video,
    BiliUser,
    MediaBangumi,
    LiveRoom,
}

impl MultiSearchType {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::BiliUser => "bili_user",
            Self::MediaBangumi => "media_bangumi",
            Self::LiveRoom => "live_room",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "视频",
            Self::BiliUser => "用户",
            Self::MediaBangumi => "番剧",
            Self::LiveRoom => "直播",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SearchSortOrder {
    #[default]
    TotalRank,
    Click,
    Pubdate,
    Dm,
    Stow,
}

impl SearchSortOrder {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::TotalRank => "totalrank",
            Self::Click => "click",
            Self::Pubdate => "pubdate",
            Self::Dm => "dm",
            Self::Stow => "stow",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum SearchDurationFilter {
    #[default]
    All = 0,
    Under10Min = 1,
    From10To30Min = 2,
    From30To60Min = 3,
    Over60Min = 4,
}

impl SearchDurationFilter {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchUserItem {
    pub mid: u64,
    pub uname: String,
    pub usign: String,
    pub upic: String,
    pub fans: u64,
    pub videos: u64,
    pub level: u64,
    pub room_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchBangumiItem {
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub areas: String,
    pub styles: String,
    pub index_show: String,
    pub score: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchLiveItem {
    pub room_id: u64,
    pub uid: u64,
    pub uname: String,
    pub title: String,
    pub cover: String,
    pub cate_name: String,
    pub online: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultiSearchEntry {
    Video(FeedCard),
    User(SearchUserItem),
    Bangumi(SearchBangumiItem),
    Live(SearchLiveItem),
}

pub fn parse_multi_search_results(search_type: MultiSearchType, json: &Value) -> Vec<MultiSearchEntry> {
    let Some(items) = json.pointer("/data/result").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|v| match search_type {
            MultiSearchType::Video => {
                let bvid = non_empty_str(v.get("bvid"))?;
                let title = strip_highlight_tags(&json_str(v.get("title")));
                Some(MultiSearchEntry::Video(FeedCard {
                    id: bvid.clone(),
                    bvid,
                    aid: v.get("aid").map(json_u64).unwrap_or(0),
                    cid: 0,
                    title,
                    up_name: json_str(v.get("author")),
                    up_mid: v.get("mid").map(json_u64).unwrap_or(0),
                    cover_url: normalize_cover_url(&json_str(v.get("pic"))),
                    duration_secs: 0,
                    view_count: v.get("play").map(json_u64).unwrap_or(0),
                    danmaku_count: v.get("video_review").map(json_u64).unwrap_or(0),
                    pubdate_ts: v.get("pubdate").map(json_i64).unwrap_or(0),
                    badge: String::new(),
                    is_live: false,
                    online_count: 0,
                    room_id: 0,
                }))
            }
            MultiSearchType::BiliUser => {
                let mid = v.get("mid").map(json_u64).unwrap_or(0);
                if mid == 0 {
                    return None;
                }
                Some(MultiSearchEntry::User(SearchUserItem {
                    mid,
                    uname: strip_highlight_tags(&json_str(v.get("uname"))),
                    usign: json_str(v.get("usign")),
                    upic: normalize_cover_url(&json_str(v.get("upic"))),
                    fans: v.get("fans").map(json_u64).unwrap_or(0),
                    videos: v.get("videos").map(json_u64).unwrap_or(0),
                    level: v.get("level").map(json_u64).unwrap_or(0),
                    room_id: v.get("room_id").map(json_u64).unwrap_or(0),
                }))
            }
            MultiSearchType::MediaBangumi => {
                let season_id = v.get("season_id").map(json_u64).unwrap_or(0);
                if season_id == 0 {
                    return None;
                }
                let score = v
                    .pointer("/media_score/score")
                    .and_then(Value::as_f64)
                    .map(|s| format!("{s:.1}"))
                    .unwrap_or_default();
                Some(MultiSearchEntry::Bangumi(SearchBangumiItem {
                    season_id,
                    title: strip_highlight_tags(&json_str(v.get("title"))),
                    cover: normalize_cover_url(&json_str(v.get("cover"))),
                    areas: json_str(v.get("areas")),
                    styles: json_str(v.get("styles")),
                    index_show: json_str(v.get("index_show")),
                    score,
                }))
            }
            MultiSearchType::LiveRoom => {
                let room_id = v.get("roomid").or_else(|| v.get("room_id")).map(json_u64).unwrap_or(0);
                if room_id == 0 {
                    return None;
                }
                Some(MultiSearchEntry::Live(SearchLiveItem {
                    room_id,
                    uid: v.get("uid").map(json_u64).unwrap_or(0),
                    uname: strip_highlight_tags(&json_str(v.get("uname"))),
                    title: strip_highlight_tags(&json_str(v.get("title"))),
                    cover: normalize_cover_url(&json_str(v.get("cover").or_else(|| v.get("user_cover")))),
                    cate_name: json_str(v.get("cate_name")),
                    online: v.get("online").map(json_u64).unwrap_or(0),
                }))
            }
        })
        .collect()
}

// ==================== Related Videos, UGC Season & Popular Rankings ====================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelatedArchiveItem {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub pic: String,
    pub owner_mid: u64,
    pub owner_name: String,
    pub duration_secs: u64,
    pub view: u64,
    pub danmaku: u64,
    pub rcmd_reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UgcSeasonEpisode {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub duration_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UgcSeasonInfo {
    pub id: u64,
    pub title: String,
    pub cover: String,
    pub ep_count: u64,
    pub episodes: Vec<UgcSeasonEpisode>,
}

#[derive(Clone)]
pub struct EcosystemClient {
    http: reqwest::Client,
    api_base: String,
    fallback_buvid3: String,
}

impl EcosystemClient {
    pub fn new() -> Result<Self, BiliError> {
        Self::with_api_base(DEFAULT_API_BASE)
    }

    pub fn with_api_base(api_base: impl Into<String>) -> Result<Self, BiliError> {
        Ok(Self {
            http: build_api_reqwest_client()?,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        })
    }

    pub async fn fetch_related(
        &self,
        session: Option<&AccountSession>,
        bvid: &str,
    ) -> Result<Vec<RelatedArchiveItem>, BiliError> {
        let query = encode_query_pairs(&[("bvid", bvid.trim().to_string())]);
        let url = format!("{}/x/web-interface/archive/related?{query}", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .get("data")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_related_item).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub async fn fetch_ranking(
        &self,
        session: Option<&AccountSession>,
        rid: u32,
    ) -> Result<Vec<RelatedArchiveItem>, BiliError> {
        let query = encode_query_pairs(&[("rid", rid.to_string()), ("type", "all".to_string())]);
        let url = format!("{}/x/web-interface/ranking/v2?{query}", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_related_item).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub async fn fetch_popular_series_one(
        &self,
        session: Option<&AccountSession>,
        number: u32,
    ) -> Result<Vec<RelatedArchiveItem>, BiliError> {
        let query = encode_query_pairs(&[("number", number.max(1).to_string())]);
        let url = format!("{}/x/web-interface/popular/series/one?{query}", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_related_item).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub async fn fetch_popular_precious(
        &self,
        session: Option<&AccountSession>,
    ) -> Result<Vec<RelatedArchiveItem>, BiliError> {
        let url = format!("{}/x/web-interface/popular/precious", self.api_base);
        let json = get_json(
            &self.http,
            &url,
            BILIBILI_REFERER,
            BILIBILI_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;
        let items = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_related_item).collect())
            .unwrap_or_default();
        Ok(items)
    }
}

fn parse_related_item(v: &Value) -> Option<RelatedArchiveItem> {
    let bvid = non_empty_str(v.get("bvid"))?;
    Some(RelatedArchiveItem {
        bvid,
        aid: v.get("aid").map(json_u64).unwrap_or(0),
        cid: v.get("cid").map(json_u64).unwrap_or(0),
        title: json_str(v.get("title")),
        pic: normalize_cover_url(&json_str(v.get("pic"))),
        owner_mid: v.pointer("/owner/mid").map(json_u64).unwrap_or(0),
        owner_name: json_str(v.pointer("/owner/name")),
        duration_secs: v.get("duration").map(json_u64).unwrap_or(0),
        view: v.pointer("/stat/view").map(json_u64).unwrap_or(0),
        danmaku: v.pointer("/stat/danmaku").map(json_u64).unwrap_or(0),
        rcmd_reason: json_str(v.pointer("/rcmd_reason/content")),
    })
}

/// Parses optional UGC season info attached to a `/x/web-interface/view` payload.
pub fn parse_ugc_season(data: &Value) -> Option<UgcSeasonInfo> {
    let s = data.get("ugc_season")?;
    let id = s.get("id").map(json_u64).unwrap_or(0);
    if id == 0 {
        return None;
    }
    let mut episodes = Vec::new();
    if let Some(sections) = s.get("sections").and_then(Value::as_array) {
        for sec in sections {
            if let Some(eps) = sec.get("episodes").and_then(Value::as_array) {
                for ep in eps {
                    if let Some(bvid) = non_empty_str(ep.get("bvid")) {
                        episodes.push(UgcSeasonEpisode {
                            bvid,
                            aid: ep.get("aid").map(json_u64).unwrap_or(0),
                            cid: ep.get("cid").map(json_u64).unwrap_or(0),
                            title: json_str(ep.get("title")),
                            duration_secs: ep.pointer("/arc/duration").map(json_u64).unwrap_or(0),
                        });
                    }
                }
            }
        }
    }
    Some(UgcSeasonInfo {
        id,
        title: json_str(s.get("title")),
        cover: normalize_cover_url(&json_str(s.get("cover"))),
        ep_count: s
            .get("ep_count")
            .map(json_u64)
            .unwrap_or(episodes.len() as u64),
        episodes,
    })
}

// ==================== Rich Comment Meta & BV Share Copy ====================

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RichCommentMeta {
    pub is_pinned: bool,
    pub up_liked: bool,
    pub pictures: Vec<String>,
    pub emote_codes: Vec<String>,
}

pub fn parse_rich_comment_meta(reply: &Value, is_pinned: bool) -> RichCommentMeta {
    let up_liked = reply
        .pointer("/up_action/like")
        .map(json_bool)
        .unwrap_or(false);
    let pictures = reply
        .pointer("/content/pictures")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| non_empty_str(p.get("img_src")).map(|u| normalize_cover_url(&u)))
                .collect()
        })
        .unwrap_or_default();
    let emote_codes = reply
        .pointer("/content/emote")
        .and_then(Value::as_object)
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();
    RichCommentMeta {
        is_pinned,
        up_liked,
        pictures,
        emote_codes,
    }
}

/// Formats a clean shareable BV link string (zero middle dots).
pub fn format_bv_share_text(bvid: &str, title: &str) -> String {
    let clean_bv = bvid.trim();
    let clean_title = title.trim();
    if clean_title.is_empty() {
        format!("https://www.bilibili.com/video/{clean_bv}")
    } else {
        format!("{clean_title} https://www.bilibili.com/video/{clean_bv}")
    }
}
