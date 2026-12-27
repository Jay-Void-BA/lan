// Live room info, danmu WS host discovery, framing, and Zig Brotli/Zlib event decoding.
// SPDX-License-Identifier: GPL-3.0-only

use lan_zig_ffi::LivePacketCodec;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::common::{
    build_api_reqwest_client, check_api_code, get_json, json_i64, json_str, json_u64,
    non_empty_str, DEFAULT_LIVE_BASE,
};
use crate::api::discover::normalize_cover_url;
use crate::error::BiliError;
use crate::http::{generate_buvid3, LIVE_ORIGIN, LIVE_REFERER};
use crate::session::AccountSession;

/// Fixed Bilibili live WebSocket binary frame header length in bytes.
pub const LIVE_HEADER_LEN: usize = 16;
/// Client heartbeat opcode (`op = 2`).
pub const LIVE_OP_HEARTBEAT: u32 = 2;
/// Server heartbeat reply / popularity opcode (`op = 3`).
pub const LIVE_OP_HEARTBEAT_REPLY: u32 = 3;
/// Server notification command opcode (`op = 5`).
pub const LIVE_OP_COMMAND: u32 = 5;
/// Client room authentication handshake opcode (`op = 7`).
pub const LIVE_OP_AUTH: u32 = 7;
/// Server authentication acknowledgment opcode (`op = 8`).
pub const LIVE_OP_AUTH_REPLY: u32 = 8;

/// Live room metadata returned by `/xlive/web-room/v1/index/getInfoByRoom`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveRoomInfo {
    pub room_id: u64,
    pub uid: u64,
    pub title: String,
    pub area_name: String,
    pub online: u64,
    pub live_status: u8,
    pub keyframe: String,
    pub user_cover: String,
    pub uname: String,
}

/// Live WebSocket endpoint entry returned inside `getDanmuInfo`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveWsHost {
    pub host: String,
    pub port: u16,
    pub wss_port: u16,
    pub ws_port: u16,
}

/// Live danmu handshake token and WebSocket host candidates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDanmuInfo {
    pub token: String,
    pub host_list: Vec<LiveWsHost>,
}

/// Typed live room event decoded via `lan_zig_ffi::LivePacketCodec`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiveRoomEvent {
    DanmuMsg {
        uid: u64,
        uname: String,
        text: String,
        color_rgb: u32,
        timestamp_ms: i64,
        medal_name: Option<String>,
        medal_level: u8,
    },
    InteractWord {
        uid: u64,
        uname: String,
        msg_type: u8,
        timestamp: i64,
    },
    SendGift {
        uid: u64,
        uname: String,
        gift_name: String,
        num: u64,
        price: u64,
        coin_type: String,
    },
    WatchedChange {
        num: u64,
        text_small: String,
    },
    OnlineRankCount {
        count: u64,
    },
    Popularity(u32),
    HeartbeatAck,
    Unknown {
        cmd: String,
    },
}

/// HTTP client for Bilibili Live room metadata and danmu WebSocket bootstrap.
#[derive(Clone)]
pub struct LiveClient {
    client: reqwest::Client,
    base_url: String,
    fallback_buvid3: String,
}

impl LiveClient {
    /// Creates a client pointing at `https://api.live.bilibili.com`.
    pub fn new() -> Result<Self, BiliError> {
        Self::with_base_url(DEFAULT_LIVE_BASE)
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

    /// Fetches live room metadata from `/xlive/web-room/v1/index/getInfoByRoom`.
    pub async fn fetch_room_info(
        &self,
        session: Option<&AccountSession>,
        room_id: u64,
    ) -> Result<LiveRoomInfo, BiliError> {
        if room_id == 0 {
            return Err(BiliError::InvalidInput(
                "room_id must be non-zero".to_string(),
            ));
        }
        let url = format!(
            "{}/xlive/web-room/v1/index/getInfoByRoom?room_id={room_id}",
            self.base_url
        );
        let json = get_json(
            &self.client,
            &url,
            LIVE_REFERER,
            LIVE_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let data = json.get("data").ok_or_else(|| BiliError::Api {
            code: -1,
            message: "live room response missing data".to_string(),
        })?;
        let room_info = data.get("room_info").unwrap_or(data);
        let anchor_base = data.pointer("/anchor_info/base_info");

        let resolved_room_id = room_info
            .get("room_id")
            .or_else(|| room_info.get("roomid"))
            .map(json_u64)
            .filter(|&id| id > 0)
            .unwrap_or(room_id);
        let uid = room_info.get("uid").map_or(0, json_u64);
        let title = json_str(room_info.get("title"));
        let area_name = json_str(room_info.get("area_name"));
        let online = room_info.get("online").map_or(0, json_u64);
        let live_status = room_info
            .get("live_status")
            .map_or(0, json_u64)
            .min(u64::from(u8::MAX)) as u8;
        let keyframe = normalize_cover_url(&json_str(room_info.get("keyframe")));
        let user_cover = normalize_cover_url(&json_str(
            room_info
                .get("user_cover")
                .or_else(|| room_info.get("cover")),
        ));
        let uname = non_empty_str(anchor_base.and_then(|v| v.get("uname")))
            .or_else(|| non_empty_str(data.get("uname")))
            .or_else(|| non_empty_str(room_info.get("uname")))
            .unwrap_or_default();

        Ok(LiveRoomInfo {
            room_id: resolved_room_id,
            uid,
            title,
            area_name,
            online,
            live_status,
            keyframe,
            user_cover,
            uname,
        })
    }

    /// Fetches live WebSocket auth token and host list from `/xlive/web-room/v1/index/getDanmuInfo`.
    pub async fn fetch_danmu_info(
        &self,
        session: Option<&AccountSession>,
        room_id: u64,
    ) -> Result<LiveDanmuInfo, BiliError> {
        if room_id == 0 {
            return Err(BiliError::InvalidInput(
                "room_id must be non-zero".to_string(),
            ));
        }
        let url = format!(
            "{}/xlive/web-room/v1/index/getDanmuInfo?id={room_id}&type=0",
            self.base_url
        );
        let json = get_json(
            &self.client,
            &url,
            LIVE_REFERER,
            LIVE_ORIGIN,
            session,
            &self.fallback_buvid3,
        )
        .await?;
        check_api_code(&json)?;

        let token = json_str(json.pointer("/data/token"));
        let host_list = json
            .pointer("/data/host_list")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_ws_host).collect())
            .unwrap_or_default();

        Ok(LiveDanmuInfo { token, host_list })
    }

    /// Builds a Bilibili live WebSocket authentication frame (`op = 7`, JSON `protover = 3`).
    pub fn build_auth_packet(room_id: u64, uid: u64, token: &str, buvid: &str) -> Vec<u8> {
        build_auth_packet(room_id, uid, token, buvid)
    }

    /// Builds a Bilibili live WebSocket heartbeat frame (`op = 2`).
    pub fn build_heartbeat_packet() -> Vec<u8> {
        build_heartbeat_packet()
    }

    /// Decodes a raw live WebSocket frame via Zig `LivePacketCodec` (plain, Zlib, or Brotli).
    pub fn decode_live_ws_frame(raw_frame: &[u8]) -> Result<Vec<LiveRoomEvent>, BiliError> {
        decode_live_ws_frame(raw_frame)
    }
}

/// Builds a 16-byte big-endian Bilibili live WS authentication packet (`op = 7`, `protover = 3`).
pub fn build_auth_packet(room_id: u64, uid: u64, token: &str, buvid: &str) -> Vec<u8> {
    let body = json!({
        "uid": uid,
        "roomid": room_id,
        "protover": 3,
        "buvid": buvid,
        "platform": "web",
        "type": 2,
        "key": token,
    })
    .to_string();
    encode_ws_packet(1, LIVE_OP_AUTH, 1, body.as_bytes())
}

/// Builds a 16-byte big-endian Bilibili live WS heartbeat packet (`op = 2`).
pub fn build_heartbeat_packet() -> Vec<u8> {
    encode_ws_packet(1, LIVE_OP_HEARTBEAT, 1, b"[object Object]")
}

/// Decodes a raw Bilibili live WebSocket binary frame using `lan_zig_ffi::LivePacketCodec`
/// (handling `proto_ver = 0` plain JSON, `proto_ver = 1` popularity BE u32, `proto_ver = 2` Zlib,
/// and `proto_ver = 3` vendored Brotli multi-packet batches).
pub fn decode_live_ws_frame(raw_frame: &[u8]) -> Result<Vec<LiveRoomEvent>, BiliError> {
    let packets = LivePacketCodec::decode(raw_frame)?;
    let mut events = Vec::with_capacity(packets.len());

    for pkt in packets {
        match pkt.op {
            LIVE_OP_HEARTBEAT_REPLY => {
                if pkt.body.len() >= 4 {
                    let pop = u32::from_be_bytes([
                        pkt.body[0],
                        pkt.body[1],
                        pkt.body[2],
                        pkt.body[3],
                    ]);
                    events.push(LiveRoomEvent::Popularity(pop));
                } else {
                    events.push(LiveRoomEvent::HeartbeatAck);
                }
            }
            LIVE_OP_AUTH_REPLY => {
                events.push(LiveRoomEvent::HeartbeatAck);
            }
            LIVE_OP_COMMAND => {
                if let Ok(json) = serde_json::from_slice::<Value>(&pkt.body) {
                    if let Some(ev) = parse_live_command(&json) {
                        events.push(ev);
                    }
                }
            }
            _ => {}
        }
    }

    Ok(events)
}

fn encode_ws_packet(proto_ver: u16, op: u32, seq: u32, body: &[u8]) -> Vec<u8> {
    let total_len = (LIVE_HEADER_LEN + body.len()) as u32;
    let mut out = Vec::with_capacity(LIVE_HEADER_LEN + body.len());
    out.extend_from_slice(&total_len.to_be_bytes());
    out.extend_from_slice(&(LIVE_HEADER_LEN as u16).to_be_bytes());
    out.extend_from_slice(&proto_ver.to_be_bytes());
    out.extend_from_slice(&op.to_be_bytes());
    out.extend_from_slice(&seq.to_be_bytes());
    out.extend_from_slice(body);
    out
}

fn parse_ws_host(item: &Value) -> Option<LiveWsHost> {
    let host = non_empty_str(item.get("host"))?;
    Some(LiveWsHost {
        host,
        port: item.get("port").map_or(2243, json_u64).min(u64::from(u16::MAX)) as u16,
        wss_port: item
            .get("wss_port")
            .map_or(443, json_u64)
            .min(u64::from(u16::MAX)) as u16,
        ws_port: item
            .get("ws_port")
            .map_or(2244, json_u64)
            .min(u64::from(u16::MAX)) as u16,
    })
}

fn parse_live_command(json: &Value) -> Option<LiveRoomEvent> {
    let cmd = json.get("cmd").and_then(Value::as_str)?;
    if cmd == "DANMU_MSG" || cmd.starts_with("DANMU_MSG:") {
        let info = json.get("info").and_then(Value::as_array)?;
        let text = info
            .get(1)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let uid = info.get(2).and_then(|v| v.get(0)).map_or(0, json_u64);
        let uname = info
            .get(2)
            .and_then(|v| v.get(1))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let color_rgb = info
            .first()
            .and_then(|v| v.get(3))
            .map_or(0x00FF_FFFF, |v| (json_u64(v) as u32) & 0x00FF_FFFF);
        let timestamp_ms = info.first().and_then(|v| v.get(4)).map_or(0, json_i64);
        let medal_level = info
            .get(3)
            .and_then(|v| v.get(0))
            .map_or(0, json_u64)
            .min(u64::from(u8::MAX)) as u8;
        let medal_name = non_empty_str(info.get(3).and_then(|v| v.get(1)));

        return Some(LiveRoomEvent::DanmuMsg {
            uid,
            uname,
            text,
            color_rgb,
            timestamp_ms,
            medal_name,
            medal_level,
        });
    }

    match cmd {
        "INTERACT_WORD" => {
            let data = json.get("data")?;
            Some(LiveRoomEvent::InteractWord {
                uid: data.get("uid").map_or(0, json_u64),
                uname: json_str(data.get("uname")),
                msg_type: data
                    .get("msg_type")
                    .map_or(1, json_u64)
                    .min(u64::from(u8::MAX)) as u8,
                timestamp: data.get("timestamp").map_or(0, json_i64),
            })
        }
        "SEND_GIFT" => {
            let data = json.get("data")?;
            Some(LiveRoomEvent::SendGift {
                uid: data.get("uid").map_or(0, json_u64),
                uname: json_str(data.get("uname")),
                gift_name: json_str(data.get("giftName").or_else(|| data.get("gift_name"))),
                num: data.get("num").map_or(1, json_u64),
                price: data.get("price").map_or(0, json_u64),
                coin_type: json_str(data.get("coin_type")),
            })
        }
        "WATCHED_CHANGE" => {
            let data = json.get("data")?;
            Some(LiveRoomEvent::WatchedChange {
                num: data.get("num").map_or(0, json_u64),
                text_small: non_empty_str(data.get("text_small"))
                    .or_else(|| non_empty_str(data.get("text_large")))
                    .unwrap_or_default(),
            })
        }
        "ONLINE_RANK_COUNT" => {
            let count = json.pointer("/data/count").map_or(0, json_u64);
            Some(LiveRoomEvent::OnlineRankCount { count })
        }
        "POPULARITY" => {
            let pop = json
                .pointer("/data/popularity")
                .or_else(|| json.get("popularity"))
                .map_or(0, json_u64)
                .min(u64::from(u32::MAX)) as u32;
            Some(LiveRoomEvent::Popularity(pop))
        }
        "HEARTBEAT_ACK" => Some(LiveRoomEvent::HeartbeatAck),
        other => Some(LiveRoomEvent::Unknown {
            cmd: other.to_string(),
        }),
    }
}
