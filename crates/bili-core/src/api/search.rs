// Ported from jay3-yy/BiliPai (SearchRepository.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::discover::{normalize_cover_url, FeedCard};
use crate::auth::wbi::{encode_rfc3986, now_sec, wbi_sign, WbiSignOptions};
use crate::error::CoreError;
use crate::http::{BiliHttpClient, RequestHeaderProfile};
use crate::session::AccountPurpose;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotSearchWord {
    pub keyword: String,
    pub show_name: String,
    pub is_hot: bool,
}

#[derive(Clone)]
pub struct SearchClient {
    http: BiliHttpClient,
}

impl SearchClient {
    pub fn new(http: BiliHttpClient) -> Self {
        Self { http }
    }

    pub async fn fetch_trending(&self) -> Result<Vec<HotSearchWord>, CoreError> {
        let frozen = self
            .http
            .sessions()
            .freeze_session_for(AccountPurpose::Main)
            .await;
        let keys = self.http.wbi().get_keys(frozen.csrf(), false).await?;

        let mut params = BTreeMap::new();
        params.insert("limit".to_string(), "10".to_string());
        let signed = wbi_sign(params, &keys, now_sec(), WbiSignOptions::default());
        let query = encode_sorted_query(&signed);

        let url = format!(
            "{}/x/web-interface/wbi/search/square?{query}",
            self.http.config().api_base
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let words = json
            .pointer("/data/trending/list")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_hot_word).collect())
            .unwrap_or_default();
        Ok(words)
    }

    pub async fn fetch_suggest(&self, term: &str) -> Result<Vec<String>, CoreError> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let url = format!(
            "{}/main/suggest?term={}&main_ver=v1",
            self.http.config().search_suggest_base,
            encode_rfc3986(trimmed)
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        if let Some(code) = json
            .get("code")
            .and_then(Value::as_i64)
            .filter(|&code| code != 0)
        {
            let message = json
                .get("message")
                .or_else(|| json.get("msg"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Err(CoreError::Api { code, message });
        }

        let suggestions = json
            .pointer("/result/tag")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        item.get("value")
                            .or_else(|| item.get("term"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(suggestions)
    }

    pub async fn search_videos(&self, keyword: &str, page: u32) -> Result<Vec<FeedCard>, CoreError> {
        let frozen = self
            .http
            .sessions()
            .freeze_session_for(AccountPurpose::Main)
            .await;
        let keys = self.http.wbi().get_keys(frozen.csrf(), false).await?;

        let mut params = BTreeMap::new();
        params.insert("search_type".to_string(), "video".to_string());
        params.insert("keyword".to_string(), keyword.to_string());
        params.insert("page".to_string(), page.max(1).to_string());

        let signed = wbi_sign(params, &keys, now_sec(), WbiSignOptions::default());
        let query = encode_sorted_query(&signed);

        let url = format!(
            "{}/x/web-interface/wbi/search/type?{query}",
            self.http.config().api_base
        );
        let (json, _) = self
            .http
            .get_json_for_purpose(&url, AccountPurpose::Main, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let cards = json
            .pointer("/data/result")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_search_video_card).collect())
            .unwrap_or_default();
        Ok(cards)
    }
}

pub fn strip_highlight_tags(input: &str) -> String {
    let mut stripped = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => stripped.push(ch),
            _ => {}
        }
    }
    decode_basic_html_entities(&stripped).trim().to_string()
}

fn decode_basic_html_entities(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn encode_sorted_query(params: &BTreeMap<String, String>) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_hot_word(item: &Value) -> Option<HotSearchWord> {
    let keyword = item
        .get("keyword")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let show_name = item
        .get("show_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| keyword.clone(), str::to_string);
    let has_icon = item
        .get("icon")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    let explicit_hot = item
        .get("is_hot")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let hot_word_type = item
        .get("word_type")
        .and_then(Value::as_i64)
        .is_some_and(|t| matches!(t, 4..=7));

    Some(HotSearchWord {
        keyword,
        show_name,
        is_hot: explicit_hot || has_icon || hot_word_type,
    })
}

fn parse_search_video_card(item: &Value) -> Option<FeedCard> {
    let bvid = item
        .get("bvid")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let aid = item
        .get("aid")
        .or_else(|| item.get("id"))
        .map_or(0, json_u64);
    let cid = item.get("cid").map_or(0, json_u64);
    let raw_title = item.get("title").and_then(Value::as_str).unwrap_or("");
    let title = strip_highlight_tags(raw_title);

    if title.is_empty() || (bvid.is_empty() && aid == 0) {
        return None;
    }

    let id = if bvid.is_empty() {
        aid.to_string()
    } else {
        bvid.clone()
    };
    let up_name = item
        .get("author")
        .or_else(|| item.pointer("/owner/name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let up_mid = item
        .get("mid")
        .or_else(|| item.pointer("/owner/mid"))
        .map_or(0, json_u64);
    let raw_cover = item.get("pic").and_then(Value::as_str).unwrap_or("");
    let duration_secs = item.get("duration").map_or(0, parse_duration);
    let view_count = item
        .get("play")
        .or_else(|| item.pointer("/stat/view"))
        .map_or(0, json_u64);
    let danmaku_count = item
        .get("video_review")
        .or_else(|| item.get("danmaku"))
        .or_else(|| item.pointer("/stat/danmaku"))
        .map_or(0, json_u64);
    let pubdate_ts = item.get("pubdate").map_or(0, json_i64);
    let badge = item
        .get("typename")
        .or_else(|| item.get("tname"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    Some(FeedCard {
        id,
        bvid,
        aid,
        cid,
        title,
        up_name,
        up_mid,
        cover_url: normalize_cover_url(raw_cover),
        duration_secs,
        view_count,
        danmaku_count,
        pubdate_ts,
        badge,
        is_live: false,
        online_count: 0,
        room_id: 0,
    })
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

fn parse_duration(v: &Value) -> u64 {
    if let Some(secs) = v.as_u64() {
        return secs;
    }
    let Some(text) = v.as_str() else {
        return 0;
    };
    if let Ok(secs) = text.parse::<u64>() {
        return secs;
    }
    text.split(':')
        .try_fold(0u64, |acc, part| {
            part.parse::<u64>().ok().map(|n| acc * 60 + n)
        })
        .unwrap_or(0)
}
