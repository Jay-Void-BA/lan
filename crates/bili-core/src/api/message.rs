// Notification center (unread, reply, like, at) and private DM client.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_bool, json_i64,
    json_str, json_u64, non_empty_str, now_unix_secs, post_form_json,
    require_authenticated_session, require_csrf, DEFAULT_API_BASE, DEFAULT_VC_BASE,
};
use crate::api::discover::normalize_cover_url;
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountSession;

/// Unread notification badge counts from `/x/msgfeed/unread`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreadCounts {
    pub reply: u64,
    pub like: u64,
    pub at: u64,
    pub sys_msg: u64,
}

impl UnreadCounts {
    /// Returns the total unread count across all notification categories.
    pub fn total(self) -> u64 {
        self.reply
            .saturating_add(self.like)
            .saturating_add(self.at)
            .saturating_add(self.sys_msg)
    }
}

/// Notification feed category for `/x/msgfeed/{reply,like,at}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MessageFeedKind {
    Reply,
    Like,
    At,
}

impl MessageFeedKind {
    fn endpoint_path(self) -> &'static str {
        match self {
            Self::Reply => "/x/msgfeed/reply",
            Self::Like => "/x/msgfeed/like",
            Self::At => "/x/msgfeed/at",
        }
    }

    fn cursor_time_param(self) -> &'static str {
        match self {
            Self::Reply => "reply_time",
            Self::Like => "like_time",
            Self::At => "at_time",
        }
    }
}

/// Normalized notification item from reply, like, or mention feeds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageFeedItem {
    pub id: u64,
    pub kind: MessageFeedKind,
    pub sender_mid: u64,
    pub sender_name: String,
    pub sender_face: String,
    pub summary: String,
    pub target_title: String,
    pub target_uri: String,
    pub timestamp: i64,
    pub counts: u64,
}

/// Paginated notification feed response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageFeedPage {
    pub items: Vec<MessageFeedItem>,
    pub cursor_id: Option<u64>,
    pub cursor_time: Option<i64>,
    pub is_end: bool,
}

/// Summary row for a private message conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmSessionSummary {
    pub talker_id: u64,
    pub session_type: u32,
    pub unread_count: u64,
    pub last_msg_content: String,
    pub last_msg_ts: i64,
    pub last_msg_seqno: u64,
}

/// Single private message inside a DM thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmMessage {
    pub msg_key: u64,
    pub msg_seqno: u64,
    pub sender_uid: u64,
    pub receiver_id: u64,
    pub msg_type: u32,
    pub content: String,
    pub timestamp: i64,
}

/// HTTP client for Bilibili notification feeds and private messages.
#[derive(Clone)]
pub struct MessageClient {
    client: reqwest::Client,
    api_base: String,
    vc_base: String,
    fallback_buvid3: String,
}

impl MessageClient {
    /// Creates a client pointing at `api.bilibili.com` and `api.vc.bilibili.com`.
    pub fn new() -> Result<Self, BiliError> {
        Self::with_bases(DEFAULT_API_BASE, DEFAULT_VC_BASE)
    }

    /// Creates a client routing both API and VC endpoints to a single base URL (ideal for `wiremock`).
    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, BiliError> {
        let base = base_url.into();
        Self::with_bases(base.clone(), base)
    }

    /// Creates a client with explicit `api_base` and `vc_base` URLs.
    pub fn with_bases(
        api_base: impl Into<String>,
        vc_base: impl Into<String>,
    ) -> Result<Self, BiliError> {
        let client = build_api_reqwest_client()?;
        Ok(Self::with_client(client, api_base, vc_base))
    }

    /// Creates a client reusing an existing `reqwest::Client`.
    pub fn with_client(
        client: reqwest::Client,
        api_base: impl Into<String>,
        vc_base: impl Into<String>,
    ) -> Self {
        Self {
            client,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            vc_base: vc_base.into().trim_end_matches('/').to_string(),
            fallback_buvid3: generate_buvid3(),
        }
    }

    /// Fetches unread notification counts from `/x/msgfeed/unread`.
    pub async fn fetch_unread(&self, session: &AccountSession) -> Result<UnreadCounts, BiliError> {
        require_authenticated_session(session)?;
        let url = format!("{}/x/msgfeed/unread", self.api_base);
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

        Ok(UnreadCounts {
            reply: json.pointer("/data/reply").map_or(0, json_u64),
            like: json.pointer("/data/like").map_or(0, json_u64),
            at: json.pointer("/data/at").map_or(0, json_u64),
            sys_msg: json.pointer("/data/sys_msg").map_or(0, json_u64),
        })
    }

    /// Fetches reply, like, or mention notifications with cursor pagination.
    pub async fn fetch_feed(
        &self,
        session: &AccountSession,
        kind: MessageFeedKind,
        cursor_id: Option<u64>,
        cursor_time: Option<i64>,
    ) -> Result<MessageFeedPage, BiliError> {
        require_authenticated_session(session)?;
        let mut query = Vec::new();
        if let Some(id) = cursor_id.filter(|&id| id > 0) {
            query.push(("id", id.to_string()));
        }
        if let Some(ts) = cursor_time.filter(|&ts| ts > 0) {
            query.push((kind.cursor_time_param(), ts.to_string()));
        }

        let url = if query.is_empty() {
            format!("{}{}", self.api_base, kind.endpoint_path())
        } else {
            format!(
                "{}{}?{}",
                self.api_base,
                kind.endpoint_path(),
                encode_query_pairs(&query)
            )
        };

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

        let mut items = Vec::new();
        if kind == MessageFeedKind::Like {
            if let Some(latest) = json
                .pointer("/data/latest/items")
                .and_then(Value::as_array)
            {
                items.extend(latest.iter().filter_map(|v| parse_feed_item(v, kind)));
            }
            if let Some(total) = json
                .pointer("/data/total/items")
                .and_then(Value::as_array)
            {
                items.extend(total.iter().filter_map(|v| parse_feed_item(v, kind)));
            }
        }
        if items.is_empty() {
            if let Some(arr) = json.pointer("/data/items").and_then(Value::as_array) {
                items.extend(arr.iter().filter_map(|v| parse_feed_item(v, kind)));
            }
        }

        let cursor_obj = json
            .pointer("/data/cursor")
            .or_else(|| json.pointer("/data/total/cursor"));
        let next_id = cursor_obj
            .and_then(|c| c.get("id"))
            .map(json_u64)
            .filter(|&id| id > 0);
        let next_time = cursor_obj
            .and_then(|c| c.get("time"))
            .map(json_i64)
            .filter(|&t| t > 0);
        let is_end = cursor_obj
            .and_then(|c| c.get("is_end"))
            .is_some_and(json_bool);

        Ok(MessageFeedPage {
            items,
            cursor_id: next_id,
            cursor_time: next_time,
            is_end,
        })
    }

    /// Fetches private message sessions from `/session_svr/v1/session_svr/get_sessions`.
    pub async fn fetch_dm_sessions(
        &self,
        session: &AccountSession,
        size: u32,
    ) -> Result<Vec<DmSessionSummary>, BiliError> {
        require_authenticated_session(session)?;
        let capped_size = size.clamp(1, 100);
        let url = format!(
            "{}/session_svr/v1/session_svr/get_sessions?session_type=1&group_fold=1&unfollow_fold=0&sort_rule=2&size={capped_size}",
            self.vc_base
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

        let sessions = json
            .pointer("/data/session_list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_dm_session).collect())
            .unwrap_or_default();
        Ok(sessions)
    }

    /// Fetches messages in a DM conversation from `/svr_sync/v1/svr_sync/fetch_session_msgs`.
    pub async fn fetch_dm_messages(
        &self,
        session: &AccountSession,
        talker_id: u64,
        size: u32,
    ) -> Result<Vec<DmMessage>, BiliError> {
        require_authenticated_session(session)?;
        if talker_id == 0 {
            return Err(BiliError::InvalidInput(
                "talker_id must be non-zero".to_string(),
            ));
        }
        let capped_size = size.clamp(1, 100);
        let url = format!(
            "{}/svr_sync/v1/svr_sync/fetch_session_msgs?talker_id={talker_id}&session_type=1&size={capped_size}",
            self.vc_base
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

        let messages = json
            .pointer("/data/messages")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_dm_message).collect())
            .unwrap_or_default();
        Ok(messages)
    }

    /// Sends a text private message via `/web_im/v1/web_im/send_msg` and returns `msg_key`.
    pub async fn send_dm_text(
        &self,
        session: &AccountSession,
        receiver_id: u64,
        sender_mid: u64,
        content: &str,
        dev_id: &str,
    ) -> Result<u64, BiliError> {
        let csrf = require_csrf(session)?;
        if receiver_id == 0 {
            return Err(BiliError::InvalidInput(
                "receiver_id must be non-zero".to_string(),
            ));
        }
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Err(BiliError::InvalidInput(
                "DM content cannot be empty".to_string(),
            ));
        }
        let effective_sender = if sender_mid > 0 {
            sender_mid
        } else {
            session.mid
        };
        if effective_sender == 0 {
            return Err(BiliError::InvalidInput(
                "sender_mid must be non-zero".to_string(),
            ));
        }
        let effective_dev_id = if dev_id.trim().is_empty() {
            Uuid::new_v4().to_string().to_uppercase()
        } else {
            dev_id.trim().to_string()
        };

        let payload = json!({ "content": trimmed }).to_string();
        let ts = now_unix_secs();
        let url = format!("{}/web_im/v1/web_im/send_msg", self.vc_base);
        let form = [
            ("msg[sender_uid]".to_string(), effective_sender.to_string()),
            ("msg[receiver_id]".to_string(), receiver_id.to_string()),
            ("msg[receiver_type]".to_string(), "1".to_string()),
            ("msg[msg_type]".to_string(), "1".to_string()),
            ("msg[msg_status]".to_string(), "0".to_string()),
            ("msg[content]".to_string(), payload),
            ("msg[dev_id]".to_string(), effective_dev_id),
            ("msg[timestamp]".to_string(), ts.to_string()),
            ("csrf".to_string(), csrf.to_string()),
            ("csrf_token".to_string(), csrf.to_string()),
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

        let msg_key = json.pointer("/data/msg_key").map_or(0, json_u64);
        Ok(msg_key)
    }
}

fn parse_feed_item(item: &Value, kind: MessageFeedKind) -> Option<MessageFeedItem> {
    let id = item.get("id").map_or(0, json_u64);
    let user = item
        .get("user")
        .or_else(|| item.pointer("/users/0"));
    let sender_mid = user.and_then(|u| u.get("mid")).map_or(0, json_u64);
    let sender_name = json_str(user.and_then(|u| u.get("nickname").or_else(|| u.get("uname"))));
    let sender_face = normalize_cover_url(&json_str(
        user.and_then(|u| u.get("avatar").or_else(|| u.get("face"))),
    ));

    let item_obj = item.get("item");
    let summary = non_empty_str(item_obj.and_then(|v| v.get("source_content")))
        .or_else(|| non_empty_str(item_obj.and_then(|v| v.get("title"))))
        .or_else(|| non_empty_str(item.get("summary")))
        .unwrap_or_default();
    let target_title = non_empty_str(item_obj.and_then(|v| v.get("title")))
        .or_else(|| non_empty_str(item_obj.and_then(|v| v.get("desc"))))
        .unwrap_or_default();
    let target_uri = non_empty_str(item_obj.and_then(|v| v.get("uri")))
        .or_else(|| non_empty_str(item_obj.and_then(|v| v.get("native_uri"))))
        .unwrap_or_default();

    let timestamp = item
        .get("reply_time")
        .or_else(|| item.get("like_time"))
        .or_else(|| item.get("at_time"))
        .or_else(|| item.get("timestamp"))
        .map_or(0, json_i64);
    let counts = item.get("counts").map_or(1, json_u64).max(1);

    if id == 0 && sender_mid == 0 && summary.is_empty() {
        return None;
    }

    Some(MessageFeedItem {
        id,
        kind,
        sender_mid,
        sender_name,
        sender_face,
        summary,
        target_title,
        target_uri,
        timestamp,
        counts,
    })
}

fn decode_dm_content(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
            if let Some(text) = parsed.get("content").and_then(Value::as_str) {
                return text.to_string();
            }
            if let Some(text) = parsed.get("title").and_then(Value::as_str) {
                return text.to_string();
            }
        }
    }
    trimmed.to_string()
}

fn parse_dm_session(item: &Value) -> Option<DmSessionSummary> {
    let talker_id = item.get("talker_id").map_or(0, json_u64);
    if talker_id == 0 {
        return None;
    }
    let session_type = item
        .get("session_type")
        .map_or(1, json_u64)
        .min(u64::from(u32::MAX)) as u32;
    let unread_count = item.get("unread_count").map_or(0, json_u64);
    let last_msg = item.get("last_msg");
    let raw_content = json_str(last_msg.and_then(|m| m.get("content")));
    let last_msg_ts = last_msg
        .and_then(|m| m.get("timestamp"))
        .or_else(|| item.get("session_ts"))
        .map_or(0, json_i64);
    let last_msg_seqno = last_msg
        .and_then(|m| m.get("msg_seqno"))
        .or_else(|| item.get("max_seqno"))
        .map_or(0, json_u64);

    Some(DmSessionSummary {
        talker_id,
        session_type,
        unread_count,
        last_msg_content: decode_dm_content(&raw_content),
        last_msg_ts,
        last_msg_seqno,
    })
}

fn parse_dm_message(item: &Value) -> Option<DmMessage> {
    let msg_key = item.get("msg_key").map_or(0, json_u64);
    let msg_seqno = item.get("msg_seqno").map_or(0, json_u64);
    let sender_uid = item.get("sender_uid").map_or(0, json_u64);
    let receiver_id = item.get("receiver_id").map_or(0, json_u64);
    if msg_key == 0 && msg_seqno == 0 && sender_uid == 0 {
        return None;
    }
    let msg_type = item
        .get("msg_type")
        .map_or(1, json_u64)
        .min(u64::from(u32::MAX)) as u32;
    let raw_content = json_str(item.get("content"));
    let timestamp = item.get("timestamp").map_or(0, json_i64);

    Some(DmMessage {
        msg_key,
        msg_seqno,
        sender_uid,
        receiver_id,
        msg_type,
        content: decode_dm_content(&raw_content),
        timestamp,
    })
}
