use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

/// Lock-free playhead clock shared with the UI thread's `NextFrame` handler
/// so Zig danmaku layout steps smoothly without blocking on player locks.
#[derive(Clone, Debug)]
pub struct PlaybackClock {
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    playing: Arc<AtomicBool>,
}

impl Default for PlaybackClock {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaybackClock {
    pub fn new() -> Self {
        Self {
            position_ms: Arc::new(AtomicU64::new(0)),
            duration_ms: Arc::new(AtomicU64::new(0)),
            playing: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn position_ms(&self) -> u64 {
        self.position_ms.load(Ordering::Acquire)
    }

    pub fn set_position_ms(&self, ms: u64) {
        self.position_ms.store(ms, Ordering::Release);
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms.load(Ordering::Acquire)
    }

    pub fn set_duration_ms(&self, ms: u64) {
        self.duration_ms.store(ms, Ordering::Release);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Acquire)
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    Buffering,
    Ended,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackSource {
    pub video_url: String,
    pub audio_url: Option<String>,
    pub hls_manifest_url: Option<String>,
    pub start_position_ms: u64,
    pub title: String,
    pub artist: String,
    pub cover_url: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformOs {
    Ios,
    Android,
    Other,
}

/// Documents and structures the OS-bridged zero-CPU-copy media pipeline contracts.
///
/// - iOS: `AVPlayer` + `CVMetalTextureCache` (GPU texture import into Makepad Metal),
///   audio via `AVAudioSession`, lock-screen controls via `MPNowPlayingInfoCenter`.
/// - Android: `AMediaExtractor` + `AMediaCodec` -> `OesDecodeSurface` (zero-copy GLES OES texture),
///   audio via `AAudio`, lock-screen controls via `MediaSession`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeBridgeCapabilities {
    pub platform: PlatformOs,
    pub zero_copy_video_path: &'static str,
    pub audio_path: &'static str,
    pub system_media_controls: &'static str,
    pub supports_hardware_decode: bool,
    pub supports_hdr: bool,
    pub supports_background_audio: bool,
    pub supports_pip: bool,
}

impl NativeBridgeCapabilities {
    pub const fn ios_contract() -> Self {
        Self {
            platform: PlatformOs::Ios,
            zero_copy_video_path: "AVPlayer + CVMetalTextureCache",
            audio_path: "AVAudioSession",
            system_media_controls: "MPNowPlayingInfoCenter",
            supports_hardware_decode: true,
            supports_hdr: true,
            supports_background_audio: true,
            supports_pip: true,
        }
    }

    pub const fn android_contract() -> Self {
        Self {
            platform: PlatformOs::Android,
            zero_copy_video_path: "AMediaExtractor + AMediaCodec -> OesDecodeSurface",
            audio_path: "AAudio",
            system_media_controls: "MediaSession",
            supports_hardware_decode: true,
            supports_hdr: true,
            supports_background_audio: true,
            supports_pip: true,
        }
    }

    pub fn current_platform() -> Self {
        if cfg!(target_os = "ios") {
            Self::ios_contract()
        } else if cfg!(target_os = "android") {
            Self::android_contract()
        } else {
            Self {
                platform: PlatformOs::Other,
                zero_copy_video_path: "Stub/None",
                audio_path: "Stub/None",
                system_media_controls: "None",
                supports_hardware_decode: false,
                supports_hdr: false,
                supports_background_audio: false,
                supports_pip: false,
            }
        }
    }
}

#[derive(Debug, Error)]
pub enum PlaybackError {
    #[error("unsupported platform backend: {0}")]
    Unsupported(&'static str),

    #[error("invalid playback source: {0}")]
    InvalidSource(String),

    #[error("playback backend failure: {0}")]
    Backend(String),
}

#[async_trait]
pub trait PlaybackBackend: Send + Sync {
    fn clock(&self) -> PlaybackClock;
    fn capabilities(&self) -> NativeBridgeCapabilities;
    fn state(&self) -> PlaybackState;

    async fn load(&self, source: PlaybackSource) -> Result<(), PlaybackError>;
    async fn play(&self) -> Result<(), PlaybackError>;
    async fn pause(&self) -> Result<(), PlaybackError>;
    async fn seek_to(&self, position_ms: u64) -> Result<(), PlaybackError>;
    async fn set_rate(&self, rate: f32) -> Result<(), PlaybackError>;
    async fn set_volume(&self, volume: f32) -> Result<(), PlaybackError>;
    async fn stop(&self) -> Result<(), PlaybackError>;
}
