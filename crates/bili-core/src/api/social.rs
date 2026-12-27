// Authenticated social write actions and 12A guest write draft preservation pool.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_i64,
    json_str, json_u64, now_unix_secs, post_form_json, require_csrf, DEFAULT_API_BASE,
};
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountSession;

const MAX_DANMAKU_CHARS: usize = 100;

/// Result returned by `/x/web-interface/archive/like/triple`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TripleResult {
    pub like: bool,
    pub coin: bool,
    pub fav: bool,
    pub multiply: u8,
}

/// Result returned by `/x/web-interface/coin/add`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoinResult {
    pub like: bool,
    pub multiply: u8,
}

/// User-created favorite folder entry from `/x/v3/fav/folder/created/list-all`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavFolderSummary {
    pub id: u64,
    pub fid: u64,
    pub mid: u64,
    pub title: String,
    pub media_count: u64,
    pub fav_state: bool,
    pub attr: u64,
}

/// Request payload for posting a root comment or nested reply via `/x/v2/reply/add`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentPostRequest {
    pub oid: u64,
    pub comment_type: u8,
    pub message: String,
    pub root: Option<u64>,
    pub parent: Option<u64>,
}

impl CommentPostRequest {
    /// Builds a root comment request for a video archive (`type = 1`).
    pub fn video_root(aid: u64, message: impl Into<String>) -> Self {
        Self {
            oid: aid,
            comment_type: 1,
            message: message.into(),
            root: None,
            parent: None,
        }
    }

    /// Builds a nested reply request targeting `root_rpid` and `parent_rpid` on a video (`type = 1`).
    pub fn video_reply(
        aid: u64,
        root_rpid: u64,
        parent_rpid: u64,
        message: impl Into<String>,
    ) -> Self {
        Self {
            oid: aid,
            comment_type: 1,
            message: message.into(),
            root: Some(root_rpid),
            parent: Some(parent_rpid),
        }
    }
}

/// Metadata returned after publishing a comment or nested reply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostedComment {
    pub rpid: u64,
    pub root: u64,
    pub parent: u64,
    pub message: String,
    pub ctime: i64,
}

/// Request payload for sending a video danmaku via `/x/v2/dm/post`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DanmakuPostRequest {
    pub aid: u64,
    pub cid: u64,
    pub message: String,
    pub progress_ms: u64,
    pub mode: u8,
    pub color_rgb: u32,
    pub font_size: u8,
    pub pool: u8,
}

impl DanmakuPostRequest {
    /// Builds a standard white scrolling danmaku (`mode = 1`, `font_size = 25`).
    pub fn scroll(aid: u64, cid: u64, progress_ms: u64, message: impl Into<String>) -> Self {
        Self {
            aid,
            cid,
            message: message.into(),
            progress_ms,
            mode: 1,
            color_rgb: 0x00FF_FFFF,
            font_size: 25,
            pool: 0,
        }
    }
}

/// Relation mutation action sent to `/x/relation/modify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum RelationAction {
    Follow = 1,
    Unfollow = 2,
    Block = 5,
    Unblock = 6,
}

impl RelationAction {
    /// Returns Bilibili's numeric `act` value.
    pub fn act_code(self) -> u8 {
        self as u8
    }
}

/// Target content descriptor for moderation reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportTarget {
    Comment {
        oid: u64,
        rpid: u64,
        comment_type: u8,
    },
    Video {
        aid: u64,
    },
    Dynamic {
        dynamic_id: u64,
    },
}

/// Request payload for submitting a content moderation report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportRequest {
    pub target: ReportTarget,
    pub reason_code: u32,
    pub detail: String,
}

/// HTTP client for authenticated Bilibili social write actions.
#[derive(Clone)]
pub struct SocialClient {
    client: reqwest::Client,
    base_url: String,
    fallback_buvid3: String,
}

impl SocialClient {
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

    /// Likes (`like = true`) or unlikes (`like = false`) a video archive.
    pub async fn set_like(
        &self,
        session: &AccountSession,
        aid: u64,
        like: bool,
    ) -> Result<(), BiliError> {
        let csrf = require_csrf(session)?;
        if aid == 0 {
            return Err(BiliError::InvalidInput("aid must be non-zero".to_string()));
        }
        let url = format!("{}/x/web-interface/archive/like", self.base_url);
        let form = [
            ("aid".to_string(), aid.to_string()),
            ("like".to_string(), if like { "1" } else { "2" }.to_string()),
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

    /// Triggers one-click triple action (like + coin + favorite) on a video archive.
    pub async fn triple_action(
        &self,
        session: &AccountSession,
        aid: u64,
    ) -> Result<TripleResult, BiliError> {
        let csrf = require_csrf(session)?;
        if aid == 0 {
            return Err(BiliError::InvalidInput("aid must be non-zero".to_string()));
        }
        let url = format!("{}/x/web-interface/archive/like/triple", self.base_url);
        let form = [
            ("aid".to_string(), aid.to_string()),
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
        check_api_code(&json)?;

        let like = json.pointer("/data/like").is_some_and(json_bool);
        let coin = json.pointer("/data/coin").is_some_and(json_bool);
        let fav = json.pointer("/data/fav").is_some_and(json_bool);
        let multiply = json
            .pointer("/data/multiply")
            .map_or(if coin { 2 } else { 0 }, |v| {
                json_u64(v).min(u64::from(u8::MAX)) as u8
            });

        Ok(TripleResult {
            like,
            coin,
            fav,
            multiply,
        })
    }

    /// Adds 1 or 2 coins to a video archive via `/x/web-interface/coin/add`.
    pub async fn add_coin(
        &self,
        session: &AccountSession,
        aid: u64,
        multiply: u8,
        select_like: bool,
    ) -> Result<CoinResult, BiliError> {
        let csrf = require_csrf(session)?;
        if aid == 0 {
            return Err(BiliError::InvalidInput("aid must be non-zero".to_string()));
        }
        if !(1..=2).contains(&multiply) {
            return Err(BiliError::InvalidInput(format!(
                "coin multiply must be 1 or 2, got {multiply}"
            )));
        }

        let url = format!("{}/x/web-interface/coin/add", self.base_url);
        let form = [
            ("aid".to_string(), aid.to_string()),
            ("multiply".to_string(), multiply.to_string()),
            (
                "select_like".to_string(),
                if select_like { "1" } else { "0" }.to_string(),
            ),
            ("cross_domain".to_string(), "true".to_string()),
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
        check_api_code(&json)?;

        let liked = json.pointer("/data/like").is_some_and(json_bool);
        Ok(CoinResult {
            like: liked,
            multiply,
        })
    }

    /// Lists all favorite folders created by `up_mid`, optionally marking membership of `rid_aid`.
    pub async fn list_fav_folders(
        &self,
        session: &AccountSession,
        up_mid: u64,
        rid_aid: Option<u64>,
    ) -> Result<Vec<FavFolderSummary>, BiliError> {
        let _csrf = require_csrf(session)?;
        if up_mid == 0 {
            return Err(BiliError::InvalidInput(
                "up_mid must be non-zero".to_string(),
            ));
        }

        let mut query = vec![("up_mid", up_mid.to_string())];
        if let Some(aid) = rid_aid.filter(|&id| id > 0) {
            query.push(("type", "2".to_string()));
            query.push(("rid", aid.to_string()));
        }

        let url = format!(
            "{}/x/v3/fav/folder/created/list-all?{}",
            self.base_url,
            encode_query_pairs(&query)
        );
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

        let folders = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_fav_folder).collect())
            .unwrap_or_default();
        Ok(folders)
    }

    /// Adds/removes a video archive across favorite folders via `/x/v3/fav/resource/deal`.
    ///
    /// Returns the server's `data.prompt` flag when present, or `true` if items were added.
    pub async fn update_fav_folders(
        &self,
        session: &AccountSession,
        rid_aid: u64,
        add_media_ids: &[u64],
        del_media_ids: &[u64],
    ) -> Result<bool, BiliError> {
        let csrf = require_csrf(session)?;
        if rid_aid == 0 {
            return Err(BiliError::InvalidInput(
                "rid_aid must be non-zero".to_string(),
            ));
        }
        if add_media_ids.is_empty() && del_media_ids.is_empty() {
            return Err(BiliError::InvalidInput(
                "add_media_ids and del_media_ids cannot both be empty".to_string(),
            ));
        }

        let add_joined = join_u64_csv(add_media_ids);
        let del_joined = join_u64_csv(del_media_ids);
        let url = format!("{}/x/v3/fav/resource/deal", self.base_url);
        let form = [
            ("rid".to_string(), rid_aid.to_string()),
            ("type".to_string(), "2".to_string()),
            ("add_media_ids".to_string(), add_joined),
            ("del_media_ids".to_string(), del_joined),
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
        check_api_code(&json)?;

        let prompt = json
            .pointer("/data/prompt")
            .map_or(!add_media_ids.is_empty(), json_bool);
        Ok(prompt)
    }

    /// Publishes a root comment or nested reply via `/x/v2/reply/add`.
    pub async fn post_comment(
        &self,
        session: &AccountSession,
        req: &CommentPostRequest,
    ) -> Result<PostedComment, BiliError> {
        let csrf = require_csrf(session)?;
        if req.oid == 0 {
            return Err(BiliError::InvalidInput("oid must be non-zero".to_string()));
        }
        let trimmed = req.message.trim();
        if trimmed.is_empty() {
            return Err(BiliError::InvalidInput(
                "comment message cannot be empty".to_string(),
            ));
        }

        let url = format!("{}/x/v2/reply/add", self.base_url);
        let mut form = vec![
            ("type".to_string(), req.comment_type.to_string()),
            ("oid".to_string(), req.oid.to_string()),
            ("message".to_string(), trimmed.to_string()),
            ("plat".to_string(), "1".to_string()),
            ("csrf".to_string(), csrf.to_string()),
        ];
        if let Some(root) = req.root.filter(|&id| id > 0) {
            form.push(("root".to_string(), root.to_string()));
        }
        if let Some(parent) = req.parent.filter(|&id| id > 0) {
            form.push(("parent".to_string(), parent.to_string()));
        }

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
        check_api_code(&json)?;

        let rpid = json
            .pointer("/data/rpid")
            .or_else(|| json.pointer("/data/reply/rpid"))
            .map_or(0, json_u64);
        let root = json
            .pointer("/data/root")
            .or_else(|| json.pointer("/data/reply/root"))
            .map_or(req.root.unwrap_or(0), json_u64);
        let parent = json
            .pointer("/data/parent")
            .or_else(|| json.pointer("/data/reply/parent"))
            .map_or(req.parent.unwrap_or(0), json_u64);
        let message = json
            .pointer("/data/reply/content/message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| trimmed.to_string());
        let ctime = json
            .pointer("/data/reply/ctime")
            .map_or(0, json_i64);

        Ok(PostedComment {
            rpid,
            root,
            parent,
            message,
            ctime,
        })
    }

    /// Sends a video danmaku via `/x/v2/dm/post`, validating text, mode (`1|4|5`), and RGB range.
    pub async fn post_danmaku(
        &self,
        session: &AccountSession,
        req: &DanmakuPostRequest,
    ) -> Result<u64, BiliError> {
        let csrf = require_csrf(session)?;
        if req.aid == 0 || req.cid == 0 {
            return Err(BiliError::InvalidInput(
                "danmaku aid and cid must be non-zero".to_string(),
            ));
        }
        let trimmed = req.message.trim();
        if trimmed.is_empty() {
            return Err(BiliError::InvalidInput(
                "danmaku message cannot be empty".to_string(),
            ));
        }
        if trimmed.chars().count() > MAX_DANMAKU_CHARS {
            return Err(BiliError::InvalidInput(format!(
                "danmaku exceeds {MAX_DANMAKU_CHARS} characters"
            )));
        }
        if !matches!(req.mode, 1 | 4 | 5) {
            return Err(BiliError::InvalidInput(format!(
                "unsupported danmaku mode {}, expected 1, 4, or 5",
                req.mode
            )));
        }
        if req.color_rgb > 0x00FF_FFFF {
            return Err(BiliError::InvalidInput(format!(
                "danmaku color_rgb out of 24-bit RGB range: {:#x}",
                req.color_rgb
            )));
        }

        let font_size = if req.font_size == 0 { 25 } else { req.font_size };
        let rnd = now_unix_secs().saturating_mul(1_000_000);
        let url = format!("{}/x/v2/dm/post", self.base_url);
        let form = [
            ("type".to_string(), "1".to_string()),
            ("oid".to_string(), req.cid.to_string()),
            ("aid".to_string(), req.aid.to_string()),
            ("msg".to_string(), trimmed.to_string()),
            ("progress".to_string(), req.progress_ms.to_string()),
            ("color".to_string(), req.color_rgb.to_string()),
            ("fontsize".to_string(), font_size.to_string()),
            ("pool".to_string(), req.pool.to_string()),
            ("mode".to_string(), req.mode.to_string()),
            ("rnd".to_string(), rnd.to_string()),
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
        check_api_code(&json)?;

        let dmid = json
            .pointer("/data/dmid")
            .or_else(|| json.pointer("/data/dmid_str"))
            .map_or(0, json_u64);
        Ok(dmid)
    }

    /// Follows, unfollows, blocks, or unblocks a user via `/x/relation/modify`.
    pub async fn modify_relation(
        &self,
        session: &AccountSession,
        fid: u64,
        action: RelationAction,
    ) -> Result<(), BiliError> {
        let csrf = require_csrf(session)?;
        if fid == 0 {
            return Err(BiliError::InvalidInput("fid must be non-zero".to_string()));
        }

        let url = format!("{}/x/relation/modify", self.base_url);
        let form = [
            ("fid".to_string(), fid.to_string()),
            ("act".to_string(), action.act_code().to_string()),
            ("re_src".to_string(), "11".to_string()),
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

    /// Submits a moderation report against a comment, video archive, or dynamic post.
    pub async fn report_content(
        &self,
        session: &AccountSession,
        req: &ReportRequest,
    ) -> Result<(), BiliError> {
        let csrf = require_csrf(session)?;
        let (path, form) = match req.target {
            ReportTarget::Comment {
                oid,
                rpid,
                comment_type,
            } => {
                if oid == 0 || rpid == 0 {
                    return Err(BiliError::InvalidInput(
                        "comment report requires non-zero oid and rpid".to_string(),
                    ));
                }
                (
                    "/x/v2/reply/report",
                    vec![
                        ("type".to_string(), comment_type.to_string()),
                        ("oid".to_string(), oid.to_string()),
                        ("rpid".to_string(), rpid.to_string()),
                        ("reason".to_string(), req.reason_code.to_string()),
                        ("content".to_string(), req.detail.trim().to_string()),
                        ("csrf".to_string(), csrf.to_string()),
                    ],
                )
            }
            ReportTarget::Video { aid } => {
                if aid == 0 {
                    return Err(BiliError::InvalidInput(
                        "video report requires non-zero aid".to_string(),
                    ));
                }
                (
                    "/x/web-interface/appeal/v2/submit",
                    vec![
                        ("aid".to_string(), aid.to_string()),
                        ("tid".to_string(), req.reason_code.to_string()),
                        ("desc".to_string(), req.detail.trim().to_string()),
                        ("csrf".to_string(), csrf.to_string()),
                    ],
                )
            }
            ReportTarget::Dynamic { dynamic_id } => {
                if dynamic_id == 0 {
                    return Err(BiliError::InvalidInput(
                        "dynamic report requires non-zero dynamic_id".to_string(),
                    ));
                }
                (
                    "/x/dynamic/feed/operate/report",
                    vec![
                        ("dynamic_id".to_string(), dynamic_id.to_string()),
                        ("reason_type".to_string(), req.reason_code.to_string()),
                        ("reason_desc".to_string(), req.detail.trim().to_string()),
                        ("csrf".to_string(), csrf.to_string()),
                    ],
                )
            }
        };

        let url = format!("{}{path}", self.base_url);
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
}

fn parse_fav_folder(item: &Value) -> Option<FavFolderSummary> {
    let id = item.get("id").map_or(0, json_u64);
    if id == 0 {
        return None;
    }
    Some(FavFolderSummary {
        id,
        fid: item.get("fid").map_or(0, json_u64),
        mid: item.get("mid").map_or(0, json_u64),
        title: json_str(item.get("title")),
        media_count: item.get("media_count").map_or(0, json_u64),
        fav_state: item.get("fav_state").is_some_and(json_bool),
        attr: item.get("attr").map_or(0, json_u64),
    })
}

fn join_u64_csv(ids: &[u64]) -> String {
    ids.iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

// ---------------- 12A Guest Write Draft Preservation ----------------

/// Identifies the composer surface where a guest started writing before login.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DraftContext {
    VideoComment {
        aid: u64,
    },
    NestedReply {
        aid: u64,
        root_rpid: u64,
        parent_rpid: u64,
    },
    VideoDanmaku {
        aid: u64,
        cid: u64,
        progress_ms: u64,
        color_rgb: u32,
        mode: u8,
    },
    StoryComment {
        aid: u64,
    },
    LiveChat {
        room_id: u64,
    },
}

/// Preserved unsent guest draft restored into the composer after login without auto-submitting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGuestDraft {
    pub context: DraftContext,
    pub text: String,
    pub saved_at_ms: u64,
}

/// In-memory 12A draft preservation pool for unsent guest inputs across login redirects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuestDraftPool {
    drafts: BTreeMap<DraftContext, SavedGuestDraft>,
}

impl GuestDraftPool {
    /// Creates an empty draft pool.
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves or overwrites a draft for `context`. Blank text clears any existing draft and returns `false`.
    pub fn save_draft(
        &mut self,
        context: DraftContext,
        text: impl Into<String>,
        saved_at_ms: u64,
    ) -> bool {
        let text = text.into();
        if text.trim().is_empty() {
            self.drafts.remove(&context);
            return false;
        }
        self.drafts.insert(
            context.clone(),
            SavedGuestDraft {
                context,
                text,
                saved_at_ms,
            },
        );
        true
    }

    /// Inspects a saved draft without removing it.
    pub fn peek_draft(&self, context: &DraftContext) -> Option<&SavedGuestDraft> {
        self.drafts.get(context)
    }

    /// Removes and returns a saved draft so the UI can prefill the composer (never auto-submitting).
    pub fn take_draft(&mut self, context: &DraftContext) -> Option<SavedGuestDraft> {
        self.drafts.remove(context)
    }

    /// Removes a specific draft if present.
    pub fn clear_draft(&mut self, context: &DraftContext) -> bool {
        self.drafts.remove(context).is_some()
    }

    /// Clears all stored guest drafts.
    pub fn clear_all(&mut self) {
        self.drafts.clear();
    }

    /// Returns the number of stored drafts.
    pub fn len(&self) -> usize {
        self.drafts.len()
    }

    /// Returns `true` when no drafts are stored.
    pub fn is_empty(&self) -> bool {
        self.drafts.is_empty()
    }

    /// Returns all currently preserved drafts in deterministic context order.
    pub fn all_drafts(&self) -> Vec<&SavedGuestDraft> {
        self.drafts.values().collect()
    }
}
