// Ported from jay3-yy/BiliPai (VideoRepository.kt, CommentRepository.kt, PlayUrlRepository.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::discover::{normalize_cover_url, FeedCard};
use crate::auth::wbi::{encode_rfc3986, now_sec, wbi_sign, WbiSignOptions};
use crate::error::CoreError;
use crate::http::{BiliHttpClient, RequestHeaderProfile};
use crate::session::AccountPurpose;

const PLAYURL_RISK_CODE: i64 = -351;
const COMMENT_PAGE_SIZE: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoPart {
    pub cid: u64,
    pub page: u32,
    pub part: String,
    pub duration_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoDetail {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub desc: String,
    pub up_name: String,
    pub up_mid: u64,
    pub up_face: String,
    pub cover_url: String,
    pub duration_secs: u64,
    pub view_count: u64,
    pub danmaku_count: u64,
    pub like_count: u64,
    pub coin_count: u64,
    pub fav_count: u64,
    pub share_count: u64,
    pub pubdate_ts: i64,
    pub pages: Vec<VideoPart>,
    pub related: Vec<FeedCard>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentSortMode {
    Hot,
    Time,
}

impl CommentSortMode {
    fn sort_param(self) -> u8 {
        match self {
            Self::Hot => 2,
            Self::Time => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentItem {
    pub rpid: u64,
    pub mid: u64,
    pub uname: String,
    pub message: String,
    pub like_count: u64,
    pub ctime: i64,
    pub reply_count: u64,
    pub sub_replies: Vec<CommentItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashStream {
    pub id: u32,
    pub base_url: String,
    pub backup_urls: Vec<String>,
    pub bandwidth: u64,
    pub mime_type: String,
    pub codecs: String,
    pub width: u32,
    pub height: u32,
    pub init_range: Option<(u64, u64)>,
    pub index_range: Option<(u64, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayUrlResult {
    pub dash_video: Vec<DashStream>,
    pub dash_audio: Vec<DashStream>,
    pub durl_urls: Vec<String>,
    pub quality: u32,
}

#[derive(Clone)]
pub struct PlayerClient {
    http: BiliHttpClient,
}

impl PlayerClient {
    pub fn new(http: BiliHttpClient) -> Self {
        Self { http }
    }

    pub async fn fetch_video_detail(&self, bvid: &str) -> Result<VideoDetail, CoreError> {
        let url = format!(
            "{}/x/web-interface/view/detail?bvid={}",
            self.http.config().api_base,
            encode_rfc3986(bvid)
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let view = json
            .pointer("/data/View")
            .ok_or_else(|| CoreError::Api {
                code: -1,
                message: "video detail response missing data.View".to_string(),
            })?;

        let pages = view
            .get("pages")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_video_part).collect())
            .unwrap_or_default();
        let related = json
            .pointer("/data/Related")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_related_card).collect())
            .unwrap_or_default();

        Ok(VideoDetail {
            bvid: view
                .get("bvid")
                .and_then(Value::as_str)
                .unwrap_or(bvid)
                .to_string(),
            aid: view.get("aid").map_or(0, json_u64),
            cid: view.get("cid").map_or(0, json_u64),
            title: view
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            desc: view
                .get("desc")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            up_name: view
                .pointer("/owner/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            up_mid: view.pointer("/owner/mid").map_or(0, json_u64),
            up_face: normalize_cover_url(
                view.pointer("/owner/face")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            ),
            cover_url: normalize_cover_url(
                view.get("pic").and_then(Value::as_str).unwrap_or(""),
            ),
            duration_secs: view.get("duration").map_or(0, json_u64),
            view_count: view.pointer("/stat/view").map_or(0, json_u64),
            danmaku_count: view.pointer("/stat/danmaku").map_or(0, json_u64),
            like_count: view.pointer("/stat/like").map_or(0, json_u64),
            coin_count: view.pointer("/stat/coin").map_or(0, json_u64),
            fav_count: view.pointer("/stat/favorite").map_or(0, json_u64),
            share_count: view.pointer("/stat/share").map_or(0, json_u64),
            pubdate_ts: view.get("pubdate").map_or(0, json_i64),
            pages,
            related,
        })
    }

    pub async fn fetch_comments(
        &self,
        aid: u64,
        sort_mode: CommentSortMode,
        page: u32,
    ) -> Result<Vec<CommentItem>, CoreError> {
        let url = format!(
            "{}/x/v2/reply?type=1&oid={aid}&sort={}&pn={}&ps={COMMENT_PAGE_SIZE}",
            self.http.config().api_base,
            sort_mode.sort_param(),
            page.max(1)
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let replies = json
            .pointer("/data/replies")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_comment_item).collect())
            .unwrap_or_default();
        Ok(replies)
    }

    pub async fn fetch_nested_replies(
        &self,
        aid: u64,
        root_rpid: u64,
        page: u32,
    ) -> Result<Vec<CommentItem>, CoreError> {
        let url = format!(
            "{}/x/v2/reply/reply?type=1&oid={aid}&root={root_rpid}&pn={}&ps={COMMENT_PAGE_SIZE}",
            self.http.config().api_base,
            page.max(1)
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let replies = json
            .pointer("/data/replies")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_comment_item).collect())
            .unwrap_or_default();
        Ok(replies)
    }

    pub async fn fetch_playurl(
        &self,
        bvid: &str,
        cid: u64,
        qn: u32,
    ) -> Result<PlayUrlResult, CoreError> {
        let frozen = self
            .http
            .sessions()
            .freeze_session_for(AccountPurpose::Playback)
            .await;
        let keys = self.http.wbi().get_keys(frozen.csrf(), false).await?;

        let mut params = BTreeMap::new();
        params.insert("bvid".to_string(), bvid.to_string());
        params.insert("cid".to_string(), cid.to_string());
        params.insert("qn".to_string(), qn.to_string());
        params.insert("fnval".to_string(), "4048".to_string());
        params.insert("fnver".to_string(), "0".to_string());
        params.insert("fourk".to_string(), "1".to_string());

        let signed = wbi_sign(params, &keys, now_sec(), WbiSignOptions::default());
        let query = signed
            .iter()
            .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
            .collect::<Vec<_>>()
            .join("&");
        let url = format!(
            "{}/x/player/wbi/playurl?{query}",
            self.http.config().api_base
        );

        let (mut json, _) = self
            .http
            .get_json_for_purpose(
                &url,
                AccountPurpose::Playback,
                RequestHeaderProfile::PlayUrl,
            )
            .await?;

        let (mut code, mut message) = response_code_and_message(&json);
        if code == PLAYURL_RISK_CODE {
            // Retry once with an ephemeral guest buvid3 (never persisted) on risk-control -351.
            json = self
                .http
                .guest_get_json(&url, RequestHeaderProfile::PlayUrl)
                .await?;
            let (retry_code, retry_message) = response_code_and_message(&json);
            code = retry_code;
            message = retry_message;
        }

        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let dash_video = json
            .pointer("/data/dash/video")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_dash_stream).collect())
            .unwrap_or_default();
        let dash_audio = json
            .pointer("/data/dash/audio")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_dash_stream).collect())
            .unwrap_or_default();

        let mut durl_urls = Vec::new();
        if let Some(durl_items) = json.pointer("/data/durl").and_then(Value::as_array) {
            for item in durl_items {
                if let Some(url_str) = item
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    durl_urls.push(url_str.to_string());
                }
                if let Some(backups) = item.get("backup_url").and_then(Value::as_array) {
                    for backup in backups {
                        if let Some(backup_str) = backup.as_str().filter(|s| !s.is_empty()) {
                            durl_urls.push(backup_str.to_string());
                        }
                    }
                }
            }
        }

        let quality = json
            .pointer("/data/quality")
            .map_or(0, json_u64)
            .min(u64::from(u32::MAX)) as u32;

        Ok(PlayUrlResult {
            dash_video,
            dash_audio,
            durl_urls,
            quality,
        })
    }
}

fn parse_video_part(item: &Value) -> Option<VideoPart> {
    let cid = item.get("cid").map_or(0, json_u64);
    if cid == 0 {
        return None;
    }
    let page = item
        .get("page")
        .map_or(1, json_u64)
        .min(u64::from(u32::MAX)) as u32;
    let part = item
        .get("part")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let duration_secs = item.get("duration").map_or(0, json_u64);
    Some(VideoPart {
        cid,
        page,
        part,
        duration_secs,
    })
}

fn parse_related_card(item: &Value) -> Option<FeedCard> {
    let bvid = item
        .get("bvid")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let aid = item.get("aid").map_or(0, json_u64);
    let cid = item.get("cid").map_or(0, json_u64);
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if title.is_empty() || (bvid.is_empty() && aid == 0) {
        return None;
    }

    let id = if bvid.is_empty() {
        aid.to_string()
    } else {
        bvid.clone()
    };
    Some(FeedCard {
        id,
        bvid,
        aid,
        cid,
        title,
        up_name: item
            .pointer("/owner/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        up_mid: item.pointer("/owner/mid").map_or(0, json_u64),
        cover_url: normalize_cover_url(item.get("pic").and_then(Value::as_str).unwrap_or("")),
        duration_secs: item.get("duration").map_or(0, json_u64),
        view_count: item.pointer("/stat/view").map_or(0, json_u64),
        danmaku_count: item.pointer("/stat/danmaku").map_or(0, json_u64),
        pubdate_ts: item.get("pubdate").map_or(0, json_i64),
        badge: item
            .get("tname")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        is_live: false,
        online_count: 0,
        room_id: 0,
    })
}

fn parse_comment_item(item: &Value) -> Option<CommentItem> {
    let rpid = item.get("rpid").map_or(0, json_u64);
    let message = item
        .pointer("/content/message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if rpid == 0 && message.is_empty() {
        return None;
    }
    let sub_replies = item
        .get("replies")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(parse_comment_item).collect())
        .unwrap_or_default();

    Some(CommentItem {
        rpid,
        mid: item
            .get("mid")
            .or_else(|| item.pointer("/member/mid"))
            .map_or(0, json_u64),
        uname: item
            .pointer("/member/uname")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        message,
        like_count: item.get("like").map_or(0, json_u64),
        ctime: item.get("ctime").map_or(0, json_i64),
        reply_count: item
            .get("rcount")
            .or_else(|| item.get("count"))
            .map_or(0, json_u64),
        sub_replies,
    })
}

fn parse_dash_stream(item: &Value) -> Option<DashStream> {
    let base_url = item
        .get("baseUrl")
        .or_else(|| item.get("base_url"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())?
        .to_string();

    let backup_urls = item
        .get("backupUrl")
        .or_else(|| item.get("backup_url"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let init_range = item
        .pointer("/SegmentBase/Initialization")
        .or_else(|| item.pointer("/segment_base/initialization"))
        .and_then(Value::as_str)
        .and_then(parse_byte_range_pair);
    let index_range = item
        .pointer("/SegmentBase/indexRange")
        .or_else(|| item.pointer("/segment_base/index_range"))
        .and_then(Value::as_str)
        .and_then(parse_byte_range_pair);

    Some(DashStream {
        id: item.get("id").map_or(0, json_u64).min(u64::from(u32::MAX)) as u32,
        base_url,
        backup_urls,
        bandwidth: item.get("bandwidth").map_or(0, json_u64),
        mime_type: item
            .get("mimeType")
            .or_else(|| item.get("mime_type"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        codecs: item
            .get("codecs")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        width: item
            .get("width")
            .map_or(0, json_u64)
            .min(u64::from(u32::MAX)) as u32,
        height: item
            .get("height")
            .map_or(0, json_u64)
            .min(u64::from(u32::MAX)) as u32,
        init_range,
        index_range,
    })
}

fn parse_byte_range_pair(raw: &str) -> Option<(u64, u64)> {
    let (start_str, end_str) = raw.trim().split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let end = end_str.trim().parse::<u64>().ok()?;
    if end < start {
        return None;
    }
    Some((start, end))
}

fn response_code_and_message(json: &Value) -> (i64, String) {
    let code = json.get("code").and_then(Value::as_i64).unwrap_or(-1);
    let message = json
        .get("message")
        .or_else(|| json.get("msg"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    (code, message)
}

fn json_u64(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_i64().and_then(|n| u64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0)
}

fn json_i64(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
        .unwrap_or(0)
}
