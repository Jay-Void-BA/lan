// Slice 9 runtime controllers: Live WS heartbeat/reconnect state machine, landscape 300dp drawer
// layout policy, system PiP state machine, QR/deep-link scanner routing, and zero-copy native surface plan.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};

use crate::media::backend::PlatformOs;

/// Standard Bilibili live WebSocket heartbeat interval (30 seconds).
pub const LIVE_HEARTBEAT_INTERVAL_MS: u64 = 30_000;
/// Maximum exponential reconnect backoff delay (30 seconds).
pub const LIVE_RECONNECT_MAX_MS: u64 = 30_000;
/// Standard landscape fullscreen right-side settings drawer width (300dp).
pub const LANDSCAPE_RIGHT_DRAWER_DP: f32 = 300.0;

// ==================== Live WS State Machine ====================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveWsConnState {
    #[default]
    Disconnected,
    Connecting,
    Authenticating,
    Connected,
    BackoffWait {
        retry_at_ms: u64,
        attempt: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveWsAction {
    None,
    SendAuth { room_id: u64 },
    SendHeartbeat,
    Reconnect { host: String, wss_port: u16 },
}

/// Deterministic state machine for Bilibili Live WebSocket connections (30s heartbeat + backoff).
#[derive(Clone, Debug)]
pub struct LiveWsRunner {
    pub room_id: u64,
    pub hosts: Vec<(String, u16)>,
    host_index: usize,
    pub state: LiveWsConnState,
    pub last_heartbeat_ms: u64,
    pub reconnect_attempt: u32,
    pub received_frames: u64,
}

impl LiveWsRunner {
    pub fn new(room_id: u64, hosts: Vec<(String, u16)>) -> Self {
        let safe_hosts = if hosts.is_empty() {
            vec![("broadcastlv.chat.bilibili.com".to_string(), 2245)]
        } else {
            hosts
        };
        Self {
            room_id,
            hosts: safe_hosts,
            host_index: 0,
            state: LiveWsConnState::Disconnected,
            last_heartbeat_ms: 0,
            reconnect_attempt: 0,
            received_frames: 0,
        }
    }

    pub fn current_host(&self) -> (&str, u16) {
        let idx = self.host_index % self.hosts.len();
        (&self.hosts[idx].0, self.hosts[idx].1)
    }

    pub fn begin_connect(&mut self) -> LiveWsAction {
        self.state = LiveWsConnState::Connecting;
        let (host, wss_port) = self.current_host();
        LiveWsAction::Reconnect {
            host: host.to_string(),
            wss_port,
        }
    }

    pub fn on_socket_open(&mut self) -> LiveWsAction {
        self.state = LiveWsConnState::Authenticating;
        LiveWsAction::SendAuth {
            room_id: self.room_id,
        }
    }

    pub fn on_auth_accepted(&mut self, now_ms: u64) -> LiveWsAction {
        self.state = LiveWsConnState::Connected;
        self.reconnect_attempt = 0;
        self.last_heartbeat_ms = now_ms;
        LiveWsAction::SendHeartbeat
    }

    pub fn on_frame_received(&mut self) {
        self.received_frames = self.received_frames.saturating_add(1);
    }

    pub fn on_disconnect(&mut self, now_ms: u64) {
        self.reconnect_attempt = self.reconnect_attempt.saturating_add(1);
        self.host_index = (self.host_index + 1) % self.hosts.len();
        let delay = compute_reconnect_backoff_ms(self.reconnect_attempt);
        self.state = LiveWsConnState::BackoffWait {
            retry_at_ms: now_ms.saturating_add(delay),
            attempt: self.reconnect_attempt,
        };
    }

    pub fn tick(&mut self, now_ms: u64) -> LiveWsAction {
        match self.state {
            LiveWsConnState::Connected => {
                if now_ms.saturating_sub(self.last_heartbeat_ms) >= LIVE_HEARTBEAT_INTERVAL_MS {
                    self.last_heartbeat_ms = now_ms;
                    LiveWsAction::SendHeartbeat
                } else {
                    LiveWsAction::None
                }
            }
            LiveWsConnState::BackoffWait { retry_at_ms, .. } if now_ms >= retry_at_ms => {
                self.begin_connect()
            }
            _ => LiveWsAction::None,
        }
    }
}

/// Computes capped exponential reconnect backoff (`1s, 2s, 4s, 8s, 16s, 30s`).
pub fn compute_reconnect_backoff_ms(attempt: u32) -> u64 {
    let shift = attempt.saturating_sub(1).min(5);
    (1_000u64.saturating_mul(1u64 << shift)).min(LIVE_RECONNECT_MAX_MS)
}

// ==================== Landscape Fullscreen & 300dp Drawer Policy ====================

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerLayoutSpec {
    pub is_landscape: bool,
    pub stage_width: f32,
    pub stage_height: f32,
    pub drawer_width: f32,
    pub show_portrait_tabs: bool,
    pub show_landscape_danmaku_controls: bool,
}

/// Computes portrait vs. landscape fullscreen player geometry honoring safe-area insets.
pub fn resolve_player_layout(
    viewport_w: f32,
    viewport_h: f32,
    safe_left: f32,
    safe_right: f32,
) -> PlayerLayoutSpec {
    let is_landscape = viewport_w > viewport_h * 1.15;
    if is_landscape {
        let usable_w = (viewport_w - safe_left - safe_right).max(320.0);
        let drawer_w = LANDSCAPE_RIGHT_DRAWER_DP.min(usable_w * 0.45);
        PlayerLayoutSpec {
            is_landscape: true,
            stage_width: viewport_w,
            stage_height: viewport_h,
            drawer_width: drawer_w,
            show_portrait_tabs: false,
            show_landscape_danmaku_controls: true,
        }
    } else {
        PlayerLayoutSpec {
            is_landscape: false,
            stage_width: viewport_w,
            stage_height: (viewport_w * 9.0 / 16.0).round(),
            drawer_width: 0.0,
            show_portrait_tabs: true,
            show_landscape_danmaku_controls: false,
        }
    }
}

// ==================== System PiP Controller ====================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PipState {
    #[default]
    Idle,
    Active,
    Restoring,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipController {
    pub state: PipState,
    pub aspect_ratio: f32,
}

impl Default for PipController {
    fn default() -> Self {
        Self {
            state: PipState::Idle,
            aspect_ratio: 16.0 / 9.0,
        }
    }
}

impl PipController {
    /// Clamps PiP aspect ratio to Android/iOS safe bounds (`1:2.39 .. 2.39:1`).
    pub fn set_video_size(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.aspect_ratio = (width as f32 / height as f32).clamp(1.0 / 2.39, 2.39);
        }
    }

    pub fn enter(&mut self) -> bool {
        if self.state == PipState::Active {
            return false;
        }
        self.state = PipState::Active;
        true
    }

    pub fn begin_restore(&mut self) {
        if self.state == PipState::Active {
            self.state = PipState::Restoring;
        }
    }

    pub fn finish_restore(&mut self) {
        self.state = PipState::Idle;
    }
}

// ==================== QR Scan & Deep-Link Router ====================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QrScanSource {
    Camera,
    Gallery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrRouteTarget {
    BilibiliLoginQr { raw_url: String },
    VideoBvid(String),
    LiveRoom(u64),
    UserSpace(u64),
    Unknown(String),
}

/// Routes a scanned QR string (from camera or gallery) to login auth or in-app destination.
pub fn route_scanned_qr(raw: &str) -> QrRouteTarget {
    let trimmed = raw.trim();
    if trimmed.contains("passport.bilibili.com") && trimmed.contains("qrcode") {
        return QrRouteTarget::BilibiliLoginQr {
            raw_url: trimmed.to_string(),
        };
    }
    if let Some(bv) = extract_bvid(trimmed) {
        return QrRouteTarget::VideoBvid(bv);
    }
    if let Some(room_id) = extract_trailing_id(trimmed, "live.bilibili.com/") {
        return QrRouteTarget::LiveRoom(room_id);
    }
    if let Some(mid) = extract_trailing_id(trimmed, "space.bilibili.com/") {
        return QrRouteTarget::UserSpace(mid);
    }
    QrRouteTarget::Unknown(trimmed.to_string())
}

fn extract_bvid(s: &str) -> Option<String> {
    let idx = s.find("BV")?;
    let rest = &s[idx..];
    let bv: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if bv.len() >= 10 { Some(bv) } else { None }
}

fn extract_trailing_id(s: &str, marker: &str) -> Option<u64> {
    let idx = s.find(marker)? + marker.len();
    let digits: String = s[idx..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok().filter(|&v| v > 0)
}

// ==================== Native Zero-Copy Surface Plan ====================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeSurfacePlan {
    pub os: PlatformOs,
    pub video_decoder: &'static str,
    pub audio_output: &'static str,
    pub texture_bridge: &'static str,
    pub background_session: &'static str,
    pub requires_external_lib: bool,
}

pub fn describe_native_surface_plan(os: PlatformOs) -> NativeSurfacePlan {
    match os {
        PlatformOs::Android => NativeSurfacePlan {
            os,
            video_decoder: "AMediaCodec (NDK)",
            audio_output: "AAudio",
            texture_bridge: "SurfaceTexture + EGLImage external OES",
            background_session: "MediaSession + ForegroundService",
            requires_external_lib: false,
        },
        PlatformOs::Ios => NativeSurfacePlan {
            os,
            video_decoder: "AVPlayer / VideoToolbox",
            audio_output: "AVAudioSession",
            texture_bridge: "CVMetalTextureCache",
            background_session: "MPNowPlayingInfoCenter + MPRemoteCommandCenter",
            requires_external_lib: false,
        },
        PlatformOs::Other => NativeSurfacePlan {
            os,
            video_decoder: "PreviewClockBackend (desktop/CI)",
            audio_output: "Muted",
            texture_bridge: "CPU cover preview",
            background_session: "None",
            requires_external_lib: false,
        },
    }
}
