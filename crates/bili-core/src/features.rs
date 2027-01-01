// Slice 10 power features: SponsorBlock skip segments, AI video summary client,
// AES-256-GCM encrypted WebDAV backup envelope, DLNA/SSDP cast discovery/SOAP helpers,
// Anime4K presets, and Gamepad mapping with explicit Android/iOS capability boundaries.
// SPDX-License-Identifier: GPL-3.0-only

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::api::common::{
    build_api_reqwest_client, check_api_code, encode_query_pairs, get_json, json_f64, json_i64,
    json_str, DEFAULT_API_BASE,
};
use crate::error::BiliError;
use crate::http::{generate_buvid3, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::media::backend::PlatformOs;
use crate::session::AccountSession;

// ==================== SponsorBlock Skip Segments ====================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SponsorCategory {
    Sponsor,
    SelfPromo,
    Interaction,
    Intro,
    Outro,
    Preview,
}

impl SponsorCategory {
    pub fn from_api_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "selfpromo" => Self::SelfPromo,
            "interaction" => Self::Interaction,
            "intro" => Self::Intro,
            "outro" => Self::Outro,
            "preview" => Self::Preview,
            _ => Self::Sponsor,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sponsor => "恰饭广告",
            Self::SelfPromo => "自我推广",
            Self::Interaction => "三连提醒",
            Self::Intro => "片头跳过",
            Self::Outro => "片尾跳过",
            Self::Preview => "预告回顾",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SponsorSegment {
    pub uuid: String,
    pub category: SponsorCategory,
    pub start_secs: f64,
    pub end_secs: f64,
}

impl SponsorSegment {
    pub fn matches(&self, position_secs: f64) -> bool {
        position_secs >= self.start_secs && position_secs < self.end_secs
    }
}

/// Finds the active skip segment at `position_secs`, respecting enabled categories.
pub fn find_skip_target<'a>(
    segments: &'a [SponsorSegment],
    enabled: &[SponsorCategory],
    position_secs: f64,
) -> Option<&'a SponsorSegment> {
    segments
        .iter()
        .find(|seg| enabled.contains(&seg.category) && seg.matches(position_secs))
}

/// Parses SponsorBlock `/api/skipSegments` JSON array into typed segments.
pub fn parse_sponsor_segments(json: &Value) -> Vec<SponsorSegment> {
    let Some(arr) = json.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let seg = item.get("segment")?.as_array()?;
            if seg.len() < 2 {
                return None;
            }
            let start = json_f64(&seg[0])?;
            let end = json_f64(&seg[1])?;
            if end <= start {
                return None;
            }
            let cat = SponsorCategory::from_api_str(&json_str(item.get("category")));
            Some(SponsorSegment {
                uuid: json_str(item.get("UUID")),
                category: cat,
                start_secs: start,
                end_secs: end,
            })
        })
        .collect()
}

// ==================== AI Video Summary ====================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSummaryPoint {
    pub timestamp_secs: i64,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSummaryResult {
    pub summary: String,
    pub points: Vec<AiSummaryPoint>,
}

#[derive(Clone)]
pub struct AiSummaryClient {
    http: reqwest::Client,
    api_base: String,
    fallback_buvid3: String,
}

impl AiSummaryClient {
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

    pub async fn fetch_summary(
        &self,
        session: Option<&AccountSession>,
        bvid: &str,
        cid: u64,
        up_mid: u64,
    ) -> Result<Option<AiSummaryResult>, BiliError> {
        let query = encode_query_pairs(&[
            ("bvid", bvid.trim().to_string()),
            ("cid", cid.to_string()),
            ("up_mid", up_mid.to_string()),
        ]);
        let url = format!("{}/x/web-interface/view/conclusion/get?{query}", self.api_base);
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
        let Some(model) = json.pointer("/data/model_result") else {
            return Ok(None);
        };
        let summary = json_str(model.get("summary"));
        if summary.trim().is_empty() {
            return Ok(None);
        }
        let mut points = Vec::new();
        if let Some(outlines) = model.get("outline").and_then(Value::as_array) {
            for outline in outlines {
                if let Some(parts) = outline.get("part_outline").and_then(Value::as_array) {
                    for part in parts {
                        let content = json_str(part.get("content"));
                        if !content.trim().is_empty() {
                            points.push(AiSummaryPoint {
                                timestamp_secs: part.get("timestamp").map(json_i64).unwrap_or(0),
                                content,
                            });
                        }
                    }
                }
            }
        }
        Ok(Some(AiSummaryResult { summary, points }))
    }
}

// ==================== AES-256-GCM WebDAV Encrypted Backup Envelope ====================

const BACKUP_MAGIC: &[u8; 6] = b"LANBK1";
const NONCE_LEN: usize = 12;

fn derive_backup_key(passphrase: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"lan-webdav-backup-v1:");
    hasher.update(passphrase.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest);
    key
}

/// Encrypts JSON backup bytes with AES-256-GCM (`LANBK1 || nonce(12) || ciphertext+tag`).
pub fn encrypt_webdav_backup(passphrase: &str, plaintext: &[u8]) -> Result<Vec<u8>, BiliError> {
    if passphrase.trim().is_empty() {
        return Err(BiliError::InvalidInput("backup passphrase cannot be empty".into()));
    }
    let key = derive_backup_key(passphrase);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| BiliError::InvalidInput(format!("aes key init failed: {e}")))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|e| BiliError::InvalidInput(format!("encrypt failed: {e}")))?;
    let mut out = Vec::with_capacity(BACKUP_MAGIC.len() + NONCE_LEN + ct.len());
    out.extend_from_slice(BACKUP_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypts and authenticates a `LANBK1` WebDAV backup payload.
pub fn decrypt_webdav_backup(passphrase: &str, envelope: &[u8]) -> Result<Vec<u8>, BiliError> {
    if envelope.len() < BACKUP_MAGIC.len() + NONCE_LEN + 16 || &envelope[..6] != BACKUP_MAGIC {
        return Err(BiliError::InvalidInput("invalid backup envelope header".into()));
    }
    let key = derive_backup_key(passphrase);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| BiliError::InvalidInput(format!("aes key init failed: {e}")))?;
    let nonce = Nonce::from_slice(&envelope[6..6 + NONCE_LEN]);
    cipher
        .decrypt(nonce, &envelope[6 + NONCE_LEN..])
        .map_err(|_| BiliError::InvalidInput("backup decryption failed (wrong passphrase or corrupted)".into()))
}

// ==================== DLNA / SSDP Cast Discovery & SOAP ====================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SsdpDevice {
    pub location: String,
    pub usn: String,
    pub st: String,
}

pub fn build_ssdp_msearch_packet() -> String {
    "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:service:AVTransport:1\r\n\r\n".to_string()
}

pub fn parse_ssdp_response(raw: &str) -> Option<SsdpDevice> {
    let mut location = None;
    let mut usn = String::new();
    let mut st = String::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "location" => location = Some(v.trim().to_string()),
                "usn" => usn = v.trim().to_string(),
                "st" => st = v.trim().to_string(),
                _ => {}
            }
        }
    }
    Some(SsdpDevice {
        location: location?,
        usn,
        st,
    })
}

pub fn build_dlna_set_uri_soap(media_url: &str, title: &str) -> String {
    let safe_url = media_url.replace('&', "&amp;").replace('<', "&lt;");
    let safe_title = title.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:SetAVTransportURI xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID><CurrentURI>{safe_url}</CurrentURI><CurrentURIMetaData>{safe_title}</CurrentURIMetaData></u:SetAVTransportURI></s:Body></s:Envelope>"
    )
}

// ==================== Anime4K, Gamepad & Capability Matrix ====================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anime4kPreset {
    #[default]
    Off,
    ModeALite,
    ModeAHq,
    ModeBLite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamepadButton {
    SouthA,
    EastB,
    WestX,
    NorthY,
    DpadLeft,
    DpadRight,
    ShoulderL,
    ShoulderR,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamepadAction {
    TogglePlayPause,
    Back,
    ToggleDanmaku,
    ToggleFullscreen,
    SeekBackward10s,
    SeekForward10s,
    PrevPart,
    NextPart,
}

pub fn map_gamepad_button(btn: GamepadButton) -> GamepadAction {
    match btn {
        GamepadButton::SouthA => GamepadAction::TogglePlayPause,
        GamepadButton::EastB => GamepadAction::Back,
        GamepadButton::WestX => GamepadAction::ToggleDanmaku,
        GamepadButton::NorthY => GamepadAction::ToggleFullscreen,
        GamepadButton::DpadLeft => GamepadAction::SeekBackward10s,
        GamepadButton::DpadRight => GamepadAction::SeekForward10s,
        GamepadButton::ShoulderL => GamepadAction::PrevPart,
        GamepadButton::ShoulderR => GamepadAction::NextPart,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureCapabilityMatrix {
    pub os: PlatformOs,
    pub sponsor_block: bool,
    pub ai_summary: bool,
    pub webdav_encrypted_backup: bool,
    pub dlna_ssdp_cast: bool,
    pub anime4k_shader: bool,
    pub gamepad_input: bool,
}

pub fn feature_capability_matrix(os: PlatformOs) -> FeatureCapabilityMatrix {
    FeatureCapabilityMatrix {
        os,
        sponsor_block: true,
        ai_summary: true,
        webdav_encrypted_backup: true,
        dlna_ssdp_cast: true,
        anime4k_shader: matches!(os, PlatformOs::Android | PlatformOs::Ios),
        gamepad_input: matches!(os, PlatformOs::Android | PlatformOs::Ios),
    }
}
