// Zero-copy OS native video decode bridge contracts, surface descriptors, and platform backends.
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::api::player::DashStream;
use crate::media::backend::{
    NativeBridgeCapabilities, PlaybackBackend, PlaybackClock, PlaybackError, PlaybackSource,
    PlaybackState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCodecPreference {
    Av1,
    Hevc,
    H264,
}

impl VideoCodecPreference {
    pub fn matches_codecs(self, codecs: &str) -> bool {
        let lower = codecs.to_ascii_lowercase();
        match self {
            Self::Av1 => lower.starts_with("av01") || lower.contains("av1"),
            Self::Hevc => {
                lower.starts_with("hev1")
                    || lower.starts_with("hvc1")
                    || lower.contains("hevc")
                    || lower.contains("h265")
            }
            Self::H264 => lower.starts_with("avc1") || lower.contains("avc"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ZeroCopySurfaceHandle {
    /// iOS zero-copy GPU import via `CVMetalTextureCache` -> Makepad Metal shader.
    MetalTextureHandle {
        texture_ptr: usize,
        width: u32,
        height: u32,
        pixel_format: u32,
        plane_index: u32,
    },
    /// Android NDK zero-copy decode surface (`AMediaCodec` -> `ANativeWindow` / `AHardwareBuffer` -> `GL_TEXTURE_EXTERNAL_OES`).
    AndroidOesHardwareBuffer {
        hardware_buffer_ptr: usize,
        native_window_ptr: usize,
        oes_texture_id: u32,
        width: u32,
        height: u32,
        transform_matrix: [f32; 16],
    },
    /// Software preview descriptor for desktop/Colab headless validation.
    SoftwarePreviewFrame {
        width: u32,
        height: u32,
        bgra_len: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct AvSyncPolicy {
    pub drift_threshold_ms: u32,
    pub max_drop_burst: u32,
    pub audio_master: bool,
}

impl Default for AvSyncPolicy {
    fn default() -> Self {
        Self {
            drift_threshold_ms: 25,
            max_drop_burst: 4,
            audio_master: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NativeDecodeConfig {
    pub codec_priority: Vec<VideoCodecPreference>,
    pub zero_copy_gpu_import: bool,
    pub audio_only: bool,
    pub av_sync: AvSyncPolicy,
}

impl Default for NativeDecodeConfig {
    fn default() -> Self {
        Self {
            codec_priority: vec![
                VideoCodecPreference::Av1,
                VideoCodecPreference::Hevc,
                VideoCodecPreference::H264,
            ],
            zero_copy_gpu_import: true,
            audio_only: false,
            av_sync: AvSyncPolicy::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BridgeDiagnostics {
    pub backend_name: &'static str,
    pub zero_copy_active: bool,
    pub audio_only: bool,
    pub playback_rate: f32,
    pub volume: f32,
    pub dropped_frames: u64,
    pub drift_ms: i32,
    pub active_surface: Option<ZeroCopySurfaceHandle>,
    pub ndk_symbols_linked: bool,
}

pub fn select_best_video_stream<'a>(
    streams: &'a [DashStream],
    preferred_qn: u32,
    codec_priority: &[VideoCodecPreference],
) -> Option<&'a DashStream> {
    if streams.is_empty() {
        return None;
    }

    let codec_rank = |codecs: &str| -> usize {
        codec_priority
            .iter()
            .position(|pref| pref.matches_codecs(codecs))
            .unwrap_or(codec_priority.len())
    };

    streams.iter().min_by_key(|stream| {
        let exact_qn = u8::from(stream.id != preferred_qn);
        let qn_below = u8::from(stream.id > preferred_qn);
        let qn_distance = stream.id.abs_diff(preferred_qn);
        let rank = codec_rank(&stream.codecs);
        (exact_qn, qn_below, rank, qn_distance, std::cmp::Reverse(stream.bandwidth))
    })
}

pub fn select_best_audio_stream(streams: &[DashStream]) -> Option<&DashStream> {
    streams.iter().max_by_key(|stream| (stream.bandwidth, stream.id))
}

#[cfg(target_os = "android")]
mod android_ndk_sys {
    use std::ffi::{c_char, c_void};

    #[link(name = "mediandk")]
    extern "C" {
        pub fn AMediaExtractor_new() -> *mut c_void;
        pub fn AMediaExtractor_delete(extractor: *mut c_void) -> i32;
        pub fn AMediaCodec_createDecoderByType(mime_type: *const c_char) -> *mut c_void;
        pub fn AMediaCodec_delete(codec: *mut c_void) -> i32;
    }

    #[link(name = "aaudio")]
    extern "C" {
        pub fn AAudio_createStreamBuilder(builder: *mut *mut c_void) -> i32;
        pub fn AAudioStreamBuilder_delete(builder: *mut c_void) -> i32;
    }

    #[allow(clippy::fn_to_numeric_cast_any)]
    pub fn probe_linked() -> bool {
        // Bind API 26 symbols so the Android linker verifies libmediandk and libaaudio.
        let syms = [
            AMediaExtractor_new as *const () as usize,
            AMediaExtractor_delete as *const () as usize,
            AMediaCodec_createDecoderByType as *const () as usize,
            AMediaCodec_delete as *const () as usize,
            AAudio_createStreamBuilder as *const () as usize,
            AAudioStreamBuilder_delete as *const () as usize,
        ];
        syms.iter().all(|&addr| addr != 0)
    }
}

#[cfg(not(target_os = "android"))]
mod android_ndk_sys {
    pub fn probe_linked() -> bool {
        false
    }
}

struct BridgeRuntimeState {
    playback_state: PlaybackState,
    config: NativeDecodeConfig,
    source: Option<PlaybackSource>,
    rate: f32,
    volume: f32,
    dropped_frames: u64,
    drift_ms: i32,
    active_surface: Option<ZeroCopySurfaceHandle>,
}

impl BridgeRuntimeState {
    fn new(config: NativeDecodeConfig) -> Self {
        Self {
            playback_state: PlaybackState::Idle,
            config,
            source: None,
            rate: 1.0,
            volume: 1.0,
            dropped_frames: 0,
            drift_ms: 0,
            active_surface: None,
        }
    }
}

fn validate_source(source: &PlaybackSource) -> Result<(), PlaybackError> {
    if source.video_url.trim().is_empty() && source.hls_manifest_url.is_none() {
        return Err(PlaybackError::InvalidSource(
            "playback source requires video_url or hls_manifest_url".to_string(),
        ));
    }
    Ok(())
}

/// Android NDK zero-copy decode backend (`AMediaExtractor` + `AMediaCodec` -> `OesDecodeSurface`, audio via `AAudio`, `MediaSession`).
pub struct AndroidNdkBridgeBackend {
    clock: PlaybackClock,
    inner: Mutex<BridgeRuntimeState>,
}

impl AndroidNdkBridgeBackend {
    pub fn new(config: NativeDecodeConfig) -> Self {
        Self {
            clock: PlaybackClock::new(),
            inner: Mutex::new(BridgeRuntimeState::new(config)),
        }
    }

    pub fn set_audio_only(&self, enabled: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.config.audio_only = enabled;
        if enabled {
            // Release video decode surface to halt GPU/MediaCodec video rendering while keeping AAudio alive.
            guard.active_surface = None;
        }
    }

    pub fn attach_oes_surface(&self, surface: ZeroCopySurfaceHandle) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.config.audio_only && matches!(surface, ZeroCopySurfaceHandle::AndroidOesHardwareBuffer { .. }) {
            guard.active_surface = Some(surface);
        }
    }

    pub fn surface_handle(&self) -> Option<ZeroCopySurfaceHandle> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_surface
            .clone()
    }

    pub fn diagnostics(&self) -> BridgeDiagnostics {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        BridgeDiagnostics {
            backend_name: "AndroidNdkBridgeBackend",
            zero_copy_active: guard.config.zero_copy_gpu_import
                && !guard.config.audio_only
                && guard.active_surface.is_some(),
            audio_only: guard.config.audio_only,
            playback_rate: guard.rate,
            volume: guard.volume,
            dropped_frames: guard.dropped_frames,
            drift_ms: guard.drift_ms,
            active_surface: guard.active_surface.clone(),
            ndk_symbols_linked: android_ndk_sys::probe_linked(),
        }
    }
}

#[async_trait]
impl PlaybackBackend for AndroidNdkBridgeBackend {
    fn clock(&self) -> PlaybackClock {
        self.clock.clone()
    }

    fn capabilities(&self) -> NativeBridgeCapabilities {
        NativeBridgeCapabilities::android_contract()
    }

    fn state(&self) -> PlaybackState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .playback_state
    }

    async fn load(&self, source: PlaybackSource) -> Result<(), PlaybackError> {
        validate_source(&source)?;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(source.start_position_ms);
        self.clock.set_playing(false);
        guard.source = Some(source);
        guard.playback_state = PlaybackState::Paused;
        guard.dropped_frames = 0;
        guard.drift_ms = 0;
        Ok(())
    }

    async fn play(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.source.is_none() {
            return Err(PlaybackError::InvalidSource("no media loaded".to_string()));
        }
        guard.playback_state = PlaybackState::Playing;
        self.clock.set_playing(true);
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Paused;
        self.clock.set_playing(false);
        Ok(())
    }

    async fn seek_to(&self, position_ms: u64) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(position_ms);
        guard.drift_ms = 0;
        Ok(())
    }

    async fn set_rate(&self, rate: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.rate = rate.clamp(0.25, 4.0);
        Ok(())
    }

    async fn set_volume(&self, volume: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.volume = volume.clamp(0.0, 1.0);
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Idle;
        guard.source = None;
        guard.active_surface = None;
        self.clock.set_playing(false);
        self.clock.set_position_ms(0);
        Ok(())
    }
}

/// iOS zero-copy decode backend contract (`AVPlayer` + `CVMetalTextureCache`, `AVAudioSession`, `MPNowPlayingInfoCenter`).
pub struct IosAvPlayerBridgeBackend {
    clock: PlaybackClock,
    inner: Mutex<BridgeRuntimeState>,
}

impl IosAvPlayerBridgeBackend {
    pub fn new(config: NativeDecodeConfig) -> Self {
        Self {
            clock: PlaybackClock::new(),
            inner: Mutex::new(BridgeRuntimeState::new(config)),
        }
    }

    pub fn set_audio_only(&self, enabled: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.config.audio_only = enabled;
        if enabled {
            // Drop CVMetalTextureCache output binding for background audio-only playback.
            guard.active_surface = None;
        }
    }

    pub fn attach_metal_texture(&self, surface: ZeroCopySurfaceHandle) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.config.audio_only && matches!(surface, ZeroCopySurfaceHandle::MetalTextureHandle { .. }) {
            guard.active_surface = Some(surface);
        }
    }

    pub fn surface_handle(&self) -> Option<ZeroCopySurfaceHandle> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active_surface
            .clone()
    }

    pub fn diagnostics(&self) -> BridgeDiagnostics {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        BridgeDiagnostics {
            backend_name: "IosAvPlayerBridgeBackend",
            zero_copy_active: guard.config.zero_copy_gpu_import
                && !guard.config.audio_only
                && guard.active_surface.is_some(),
            audio_only: guard.config.audio_only,
            playback_rate: guard.rate,
            volume: guard.volume,
            dropped_frames: guard.dropped_frames,
            drift_ms: guard.drift_ms,
            active_surface: guard.active_surface.clone(),
            ndk_symbols_linked: false,
        }
    }
}

#[async_trait]
impl PlaybackBackend for IosAvPlayerBridgeBackend {
    fn clock(&self) -> PlaybackClock {
        self.clock.clone()
    }

    fn capabilities(&self) -> NativeBridgeCapabilities {
        NativeBridgeCapabilities::ios_contract()
    }

    fn state(&self) -> PlaybackState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .playback_state
    }

    async fn load(&self, source: PlaybackSource) -> Result<(), PlaybackError> {
        validate_source(&source)?;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(source.start_position_ms);
        self.clock.set_playing(false);
        guard.source = Some(source);
        guard.playback_state = PlaybackState::Paused;
        guard.dropped_frames = 0;
        guard.drift_ms = 0;
        Ok(())
    }

    async fn play(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.source.is_none() {
            return Err(PlaybackError::InvalidSource("no media loaded".to_string()));
        }
        guard.playback_state = PlaybackState::Playing;
        self.clock.set_playing(true);
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Paused;
        self.clock.set_playing(false);
        Ok(())
    }

    async fn seek_to(&self, position_ms: u64) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(position_ms);
        guard.drift_ms = 0;
        Ok(())
    }

    async fn set_rate(&self, rate: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.rate = rate.clamp(0.25, 4.0);
        Ok(())
    }

    async fn set_volume(&self, volume: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.volume = volume.clamp(0.0, 1.0);
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Idle;
        guard.source = None;
        guard.active_surface = None;
        self.clock.set_playing(false);
        self.clock.set_position_ms(0);
        Ok(())
    }
}

/// Deterministic clock-driven backend for desktop/Colab tests and headless validation.
pub struct PreviewClockBackend {
    clock: PlaybackClock,
    inner: Mutex<BridgeRuntimeState>,
}

impl PreviewClockBackend {
    pub fn new(config: NativeDecodeConfig) -> Self {
        Self {
            clock: PlaybackClock::new(),
            inner: Mutex::new(BridgeRuntimeState::new(config)),
        }
    }

    pub fn advance_ms(&self, delta_ms: u64) {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.playback_state != PlaybackState::Playing {
            return;
        }
        let scaled = (delta_ms as f64 * f64::from(guard.rate)).round().max(0.0) as u64;
        let next = self.clock.position_ms().saturating_add(scaled);
        self.clock.set_position_ms(next);
    }

    pub fn set_audio_only(&self, enabled: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.config.audio_only = enabled;
        if enabled {
            guard.active_surface = None;
        } else {
            guard.active_surface = Some(ZeroCopySurfaceHandle::SoftwarePreviewFrame {
                width: 1280,
                height: 720,
                bgra_len: 1280 * 720 * 4,
            });
        }
    }

    pub fn diagnostics(&self) -> BridgeDiagnostics {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        BridgeDiagnostics {
            backend_name: "PreviewClockBackend",
            zero_copy_active: false,
            audio_only: guard.config.audio_only,
            playback_rate: guard.rate,
            volume: guard.volume,
            dropped_frames: guard.dropped_frames,
            drift_ms: guard.drift_ms,
            active_surface: guard.active_surface.clone(),
            ndk_symbols_linked: false,
        }
    }
}

#[async_trait]
impl PlaybackBackend for PreviewClockBackend {
    fn clock(&self) -> PlaybackClock {
        self.clock.clone()
    }

    fn capabilities(&self) -> NativeBridgeCapabilities {
        NativeBridgeCapabilities::current_platform()
    }

    fn state(&self) -> PlaybackState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .playback_state
    }

    async fn load(&self, source: PlaybackSource) -> Result<(), PlaybackError> {
        validate_source(&source)?;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(source.start_position_ms);
        self.clock.set_playing(false);
        guard.source = Some(source);
        guard.playback_state = PlaybackState::Paused;
        guard.active_surface = if guard.config.audio_only {
            None
        } else {
            Some(ZeroCopySurfaceHandle::SoftwarePreviewFrame {
                width: 1280,
                height: 720,
                bgra_len: 1280 * 720 * 4,
            })
        };
        Ok(())
    }

    async fn play(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.source.is_none() {
            return Err(PlaybackError::InvalidSource("no media loaded".to_string()));
        }
        guard.playback_state = PlaybackState::Playing;
        self.clock.set_playing(true);
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Paused;
        self.clock.set_playing(false);
        Ok(())
    }

    async fn seek_to(&self, position_ms: u64) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.clock.set_position_ms(position_ms);
        guard.drift_ms = 0;
        Ok(())
    }

    async fn set_rate(&self, rate: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.rate = rate.clamp(0.25, 4.0);
        Ok(())
    }

    async fn set_volume(&self, volume: f32) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.volume = volume.clamp(0.0, 1.0);
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlaybackError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.playback_state = PlaybackState::Idle;
        guard.source = None;
        guard.active_surface = None;
        self.clock.set_playing(false);
        self.clock.set_position_ms(0);
        Ok(())
    }
}

pub fn create_platform_backend(config: NativeDecodeConfig) -> Arc<dyn PlaybackBackend> {
    if cfg!(target_os = "ios") {
        Arc::new(IosAvPlayerBridgeBackend::new(config))
    } else if cfg!(target_os = "android") {
        Arc::new(AndroidNdkBridgeBackend::new(config))
    } else {
        Arc::new(PreviewClockBackend::new(config))
    }
}
