use std::collections::BTreeMap;
use std::sync::Arc;

use reqwest::header::{COOKIE, ORIGIN, REFERER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::auth::wbi::{encode_rfc3986, now_sec, wbi_sign, WbiKeyManager, WbiSignOptions};
use crate::error::CoreError;
use crate::http::headers::{build_guest_reqwest_client, generate_buvid3, is_bilibili_domain};

const DEFAULT_API_BASE: &str = "https://api.bilibili.com";
const DEFAULT_LIVE_BASE: &str = "https://api.live.bilibili.com";
const BILIBILI_REFERER: &str = "https://www.bilibili.com/";
const BILIBILI_ORIGIN: &str = "https://www.bilibili.com";
const LIVE_REFERER: &str = "https://live.bilibili.com/";
const LIVE_ORIGIN: &str = "https://live.bilibili.com";
const DEFAULT_PAGE_SIZE: u32 = 16;
const MAX_COVER_WIDTH: u32 = 640;
const BLUR_RADIUS: isize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiscoverChannel {
    #[default]
    Recommend,
    Popular,
    Partition,
    Live,
}

impl DiscoverChannel {
    pub const ALL: [DiscoverChannel; 4] = [
        Self::Recommend,
        Self::Popular,
        Self::Partition,
        Self::Live,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Recommend => "推荐",
            Self::Popular => "热门",
            Self::Partition => "分区",
            Self::Live => "直播",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Recommend => 0,
            Self::Popular => 1,
            Self::Partition => 2,
            Self::Live => 3,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Popular,
            2 => Self::Partition,
            3 => Self::Live,
            _ => Self::Recommend,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedCard {
    pub id: String,
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub up_name: String,
    pub up_mid: u64,
    pub cover_url: String,
    pub duration_secs: u64,
    pub view_count: u64,
    pub danmaku_count: u64,
    pub pubdate_ts: i64,
    pub badge: String,
    pub is_live: bool,
    pub online_count: u64,
    pub room_id: u64,
}

#[derive(Clone, Debug)]
pub struct CoverImageData {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub is_portrait: bool,
    pub blur_width: u32,
    pub blur_height: u32,
    pub blur_rgba: Vec<u8>,
}

pub fn format_count_cn(n: u64) -> String {
    if n >= 100_000_000 {
        format!("{:.1}亿", n as f64 / 100_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_duration(secs: u64) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

pub fn normalize_cover_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let upgraded = if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("https://{rest}")
    } else if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    };

    let Ok(mut parsed) = Url::parse(&upgraded) else {
        return upgraded;
    };

    let is_hdslb = parsed.host_str().is_some_and(|host| {
        let lower = host.trim_end_matches('.').to_ascii_lowercase();
        lower == "hdslb.com"
            || lower
                .strip_suffix("hdslb.com")
                .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.'))
    });

    if is_hdslb
        && parsed.query().is_none()
        && !parsed.path().is_empty()
        && !parsed.path().contains('@')
    {
        let new_path = format!("{}@480w_300h_1c.jpg", parsed.path());
        parsed.set_path(&new_path);
        return parsed.to_string();
    }

    upgraded
}

fn box_blur_pass(src: &[u8], dst: &mut [u8], width: usize, height: usize, horizontal: bool) {
    let w_max = width as isize - 1;
    let h_max = height as isize - 1;
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for d in -BLUR_RADIUS..=BLUR_RADIUS {
                let (sx, sy) = if horizontal {
                    ((x as isize + d).clamp(0, w_max) as usize, y)
                } else {
                    (x, (y as isize + d).clamp(0, h_max) as usize)
                };
                let idx = (sy * width + sx) * 4;
                sum[0] += u32::from(src[idx]);
                sum[1] += u32::from(src[idx + 1]);
                sum[2] += u32::from(src[idx + 2]);
                sum[3] += u32::from(src[idx + 3]);
                count += 1;
            }
            let out = (y * width + x) * 4;
            dst[out] = (sum[0] / count) as u8;
            dst[out + 1] = (sum[1] / count) as u8;
            dst[out + 2] = (sum[2] / count) as u8;
            dst[out + 3] = (sum[3] / count) as u8;
        }
    }
}

pub fn generate_downsampled_blur_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
) -> (u32, u32, Vec<u8>) {
    let required = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width == 0 || height == 0 || rgba.len() < required {
        return (0, 0, Vec::new());
    }

    let bw = (width / 8).clamp(16, 96);
    let bh = (height / 8).clamp(16, 96);
    let src_w = width as usize;
    let src_h = height as usize;
    let dst_w = bw as usize;
    let dst_h = bh as usize;

    let mut buf = vec![0u8; dst_w * dst_h * 4];
    for y in 0..dst_h {
        let y0 = y * src_h / dst_h;
        let y1 = (((y + 1) * src_h) / dst_h).max(y0 + 1).min(src_h);
        for x in 0..dst_w {
            let x0 = x * src_w / dst_w;
            let x1 = (((x + 1) * src_w) / dst_w).max(x0 + 1).min(src_w);
            let mut sum_r = 0u64;
            let mut sum_g = 0u64;
            let mut sum_b = 0u64;
            let mut sum_a = 0u64;
            let mut count = 0u64;
            for sy in y0..y1 {
                let row_offset = sy * src_w * 4;
                for sx in x0..x1 {
                    let idx = row_offset + sx * 4;
                    sum_r += u64::from(rgba[idx]);
                    sum_g += u64::from(rgba[idx + 1]);
                    sum_b += u64::from(rgba[idx + 2]);
                    sum_a += u64::from(rgba[idx + 3]);
                    count += 1;
                }
            }
            let out_idx = (y * dst_w + x) * 4;
            buf[out_idx] = (sum_r / count) as u8;
            buf[out_idx + 1] = (sum_g / count) as u8;
            buf[out_idx + 2] = (sum_b / count) as u8;
            buf[out_idx + 3] = (sum_a / count) as u8;
        }
    }

    let mut scratch = vec![0u8; buf.len()];
    for _ in 0..2 {
        box_blur_pass(&buf, &mut scratch, dst_w, dst_h, true);
        box_blur_pass(&scratch, &mut buf, dst_w, dst_h, false);
    }

    for px in buf.as_chunks_mut::<4>().0 {
        px[0] = (f32::from(px[0]) * 0.55) as u8;
        px[1] = (f32::from(px[1]) * 0.55) as u8;
        px[2] = (f32::from(px[2]) * 0.55) as u8;
    }

    (bw, bh, buf)
}

pub fn rgba_to_bgra_u32(rgba: &[u8]) -> Vec<u32> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|px| {
            let r = u32::from(px[0]);
            let g = u32::from(px[1]);
            let b = u32::from(px[2]);
            let a = u32::from(px[3]);
            (a << 24) | (r << 16) | (g << 8) | b
        })
        .collect()
}

struct DiscoverClientInner {
    client: reqwest::Client,
    wbi: WbiKeyManager,
    buvid3: String,
    api_base: String,
    live_base: String,
}

#[derive(Clone)]
pub struct DiscoverClient {
    inner: Arc<DiscoverClientInner>,
}

impl DiscoverClient {
    pub fn new_guest() -> Result<Self, CoreError> {
        Self::new_with_bases(DEFAULT_API_BASE.to_string(), DEFAULT_LIVE_BASE.to_string())
    }

    pub fn new_with_bases(api_base: String, live_base: String) -> Result<Self, CoreError> {
        let client = build_guest_reqwest_client()?;
        let api_base = api_base.trim_end_matches('/').to_string();
        let live_base = live_base.trim_end_matches('/').to_string();
        let wbi = WbiKeyManager::new(api_base.clone(), client.clone());
        let buvid3 = generate_buvid3();
        Ok(Self {
            inner: Arc::new(DiscoverClientInner {
                client,
                wbi,
                buvid3,
                api_base,
                live_base,
            }),
        })
    }

    pub async fn fetch_channel(
        &self,
        channel: DiscoverChannel,
        page: u32,
    ) -> Result<Vec<FeedCard>, CoreError> {
        let page = page.max(1);
        match channel {
            DiscoverChannel::Recommend => self.fetch_recommend(page).await,
            DiscoverChannel::Popular => self.fetch_popular(page, DEFAULT_PAGE_SIZE).await,
            DiscoverChannel::Partition => self.fetch_partition(page).await,
            DiscoverChannel::Live => self.fetch_live(page).await,
        }
    }

    pub async fn fetch_cover(&self, url: &str) -> Result<CoverImageData, CoreError> {
        let parsed = Url::parse(url).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(CoreError::InvalidUrl(format!(
                "unsupported scheme: {}",
                parsed.scheme()
            )));
        }

        let mut req = self.inner.client.get(parsed.as_str());
        if parsed.host_str().is_some_and(is_bilibili_domain) {
            req = req.header(REFERER, BILIBILI_REFERER);
        }

        let resp = req.send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        let decoded =
            image::load_from_memory(&bytes).map_err(|err| CoreError::ImageDecode(err.to_string()))?;

        let resized = if decoded.width() > MAX_COVER_WIDTH {
            let target_h = ((u64::from(decoded.height()) * u64::from(MAX_COVER_WIDTH))
                / u64::from(decoded.width()))
            .max(1) as u32;
            decoded.resize(
                MAX_COVER_WIDTH,
                target_h,
                image::imageops::FilterType::Triangle,
            )
        } else {
            decoded
        };

        let rgba_img = resized.to_rgba8();
        let width = rgba_img.width();
        let height = rgba_img.height();
        let rgba = rgba_img.into_raw();
        let is_portrait = height > width;
        let (blur_width, blur_height, blur_rgba) = if is_portrait {
            generate_downsampled_blur_rgba(&rgba, width, height)
        } else {
            (0, 0, Vec::new())
        };

        Ok(CoverImageData {
            url: url.to_string(),
            width,
            height,
            rgba,
            is_portrait,
            blur_width,
            blur_height,
            blur_rgba,
        })
    }

    async fn fetch_recommend(&self, page: u32) -> Result<Vec<FeedCard>, CoreError> {
        let keys = match self.inner.wbi.get_keys(None, false).await {
            Ok(keys) => keys,
            Err(_) => return self.fetch_popular(page, DEFAULT_PAGE_SIZE).await,
        };

        let mut params = BTreeMap::new();
        params.insert("fresh_type".to_string(), "3".to_string());
        params.insert("version".to_string(), "1".to_string());
        params.insert("ps".to_string(), DEFAULT_PAGE_SIZE.to_string());
        params.insert("fresh_idx".to_string(), page.to_string());

        let signed = wbi_sign(params, &keys, now_sec(), WbiSignOptions::default());
        let query = signed
            .iter()
            .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
            .collect::<Vec<_>>()
            .join("&");
        let url = format!(
            "{}/x/web-interface/wbi/index/top/feed/rcmd?{query}",
            self.inner.api_base
        );

        let json = self
            .get_json(&url, BILIBILI_REFERER, BILIBILI_ORIGIN)
            .await?;
        let (code, _) = response_code_and_message(&json);
        if code != 0 {
            return self.fetch_popular(page, DEFAULT_PAGE_SIZE).await;
        }

        let cards = json
            .pointer("/data/item")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(parse_video_card)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if cards.is_empty() {
            return self.fetch_popular(page, DEFAULT_PAGE_SIZE).await;
        }
        Ok(cards)
    }

    async fn fetch_popular(&self, page: u32, page_size: u32) -> Result<Vec<FeedCard>, CoreError> {
        let url = format!(
            "{}/x/web-interface/popular?pn={page}&ps={page_size}",
            self.inner.api_base
        );
        let json = self
            .get_json(&url, BILIBILI_REFERER, BILIBILI_ORIGIN)
            .await?;
        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        Ok(json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(parse_video_card)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default())
    }

    async fn fetch_partition(&self, page: u32) -> Result<Vec<FeedCard>, CoreError> {
        let url = format!(
            "{}/x/web-interface/ranking/v2?rid=0&type=all",
            self.inner.api_base
        );
        let json = self
            .get_json(&url, BILIBILI_REFERER, BILIBILI_ORIGIN)
            .await?;
        let (code, _) = response_code_and_message(&json);
        if code != 0 {
            return self.fetch_popular(page, DEFAULT_PAGE_SIZE).await;
        }

        let cards = json
            .pointer("/data/list")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(parse_video_card)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if cards.is_empty() {
            return self.fetch_popular(page, DEFAULT_PAGE_SIZE).await;
        }
        Ok(cards)
    }

    async fn fetch_live(&self, page: u32) -> Result<Vec<FeedCard>, CoreError> {
        let url = format!(
            "{}/room/v3/area/getRoomList?platform=web&parent_area_id=0&area_id=0&sort_type=online&page={page}&page_size={DEFAULT_PAGE_SIZE}",
            self.inner.live_base
        );
        let json = self.get_json(&url, LIVE_REFERER, LIVE_ORIGIN).await?;
        let (code, _) = response_code_and_message(&json);
        if code == 0 {
            let cards = json
                .pointer("/data/list")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(parse_live_card).collect::<Vec<_>>())
                .unwrap_or_default();
            if !cards.is_empty() {
                return Ok(cards);
            }
        }

        self.fetch_live_fallback().await
    }

    async fn fetch_live_fallback(&self) -> Result<Vec<FeedCard>, CoreError> {
        let url = format!(
            "{}/xlive/web-interface/v1/webMain/getList?platform=web",
            self.inner.live_base
        );
        let json = self.get_json(&url, LIVE_REFERER, LIVE_ORIGIN).await?;
        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        Ok(json
            .pointer("/data/recommend_room_list")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_live_card).collect::<Vec<_>>())
            .unwrap_or_default())
    }

    async fn get_json(
        &self,
        url: &str,
        referer: &str,
        origin: &str,
    ) -> Result<Value, CoreError> {
        let resp = self
            .inner
            .client
            .get(url)
            .header(REFERER, referer)
            .header(ORIGIN, origin)
            .header(COOKIE, format!("buvid3={}", self.inner.buvid3))
            .send()
            .await?
            .error_for_status()?;
        let bytes = resp.bytes().await?;
        serde_json::from_slice(&bytes).map_err(CoreError::from)
    }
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

fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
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

fn parse_video_card(item: &Value) -> Option<FeedCard> {
    if matches!(
        item.get("goto").and_then(Value::as_str),
        Some("ad" | "banner")
    ) {
        return None;
    }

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
    let up_name = item
        .pointer("/owner/name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let up_mid = item.pointer("/owner/mid").map_or(0, json_u64);
    let raw_cover = item.get("pic").and_then(Value::as_str).unwrap_or("");
    let duration_secs = item.get("duration").map_or(0, parse_duration);
    let view_count = item.pointer("/stat/view").map_or(0, json_u64);
    let danmaku_count = item.pointer("/stat/danmaku").map_or(0, json_u64);
    let pubdate_ts = item.get("pubdate").map_or(0, json_i64);
    let badge = non_empty_str(item.pointer("/rcmd_reason/content"))
        .or_else(|| non_empty_str(item.get("tname")))
        .unwrap_or_default();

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

fn parse_live_card(item: &Value) -> Option<FeedCard> {
    let room_id = item
        .get("roomid")
        .or_else(|| item.get("room_id"))
        .map_or(0, json_u64);
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    if room_id == 0 && title.is_empty() {
        return None;
    }

    let up_name = item
        .get("uname")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let up_mid = item.get("uid").map_or(0, json_u64);
    let raw_cover = non_empty_str(item.get("cover"))
        .or_else(|| non_empty_str(item.get("user_cover")))
        .or_else(|| non_empty_str(item.get("system_cover")))
        .unwrap_or_default();
    let online_count = item.get("online").map_or(0, json_u64);
    let badge = non_empty_str(item.get("area_name"))
        .or_else(|| non_empty_str(item.get("parent_name")))
        .unwrap_or_default();

    Some(FeedCard {
        id: format!("live:{room_id}"),
        bvid: String::new(),
        aid: 0,
        cid: 0,
        title,
        up_name,
        up_mid,
        cover_url: normalize_cover_url(&raw_cover),
        duration_secs: 0,
        view_count: 0,
        danmaku_count: 0,
        pubdate_ts: 0,
        badge,
        is_live: true,
        online_count,
        room_id,
    })
}
