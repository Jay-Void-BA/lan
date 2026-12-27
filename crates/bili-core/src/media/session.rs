// End-to-end Slice 3 playback session orchestrator binding playurl, LoopbackProxy,
// Zig MediaRingBuffer, DanmakuEngine, MaskDecoder, and OS PlaybackBackend.
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use lan_zig_ffi::{DanmakuEngine, DanmakuPlacement, DanmakuViewport, MaskDecoder, ZigError};

use crate::api::danmaku::{to_zig_danmaku_inputs, DanmakuClient};
use crate::api::player::PlayerClient;
use crate::error::CoreError;
use crate::media::backend::{PlaybackBackend, PlaybackClock, PlaybackError, PlaybackSource};
use crate::media::native_bridge::{
    select_best_audio_stream, select_best_video_stream, NativeDecodeConfig,
};
use crate::media::proxy::{
    generate_ios_fmp4_hls_master, generate_ios_fmp4_hls_media, HlsAudioRendition, HlsVariant,
    LoopbackProxy,
};

#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackSessionOptions {
    pub preferred_qn: u32,
    pub decode_config: NativeDecodeConfig,
    pub danmaku_viewport: DanmakuViewport,
    pub danmaku_font_scale: f32,
    pub load_danmaku: bool,
    pub load_mask: bool,
    pub force_bilibili_referer: bool,
    pub duration_secs: f64,
}

impl Default for PlaybackSessionOptions {
    fn default() -> Self {
        Self {
            preferred_qn: 80,
            decode_config: NativeDecodeConfig::default(),
            danmaku_viewport: DanmakuViewport {
                width: 1280.0,
                height: 720.0,
                line_height: 36.0,
                top_margin: 12.0,
                area_ratio: 0.75,
                density_limit: 0,
                speed_scale: 1.0,
            },
            danmaku_font_scale: 1.0,
            load_danmaku: true,
            load_mask: true,
            force_bilibili_referer: false,
            duration_secs: 60.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackSessionDiagnostics {
    pub bvid: String,
    pub cid: u64,
    pub quality: u32,
    pub video_codec: String,
    pub audio_codec: String,
    pub proxy_video_url: Option<String>,
    pub proxy_audio_url: Option<String>,
    pub hls_master_manifest: Option<String>,
    pub danmaku_count: usize,
    pub mask_loaded: bool,
    pub video_ring_buffered_bytes: usize,
    pub playhead_ms: u64,
    pub speed: f32,
    pub volume: f32,
    pub audio_only: bool,
}

pub struct PlaybackSessionHandle {
    bvid: String,
    cid: u64,
    quality: u32,
    video_codec: String,
    audio_codec: String,
    proxy: Arc<LoopbackProxy>,
    video_stream_id: Option<String>,
    audio_stream_id: Option<String>,
    proxy_video_url: Option<String>,
    proxy_audio_url: Option<String>,
    hls_master_manifest: Option<String>,
    danmaku_count: usize,
    mask_loaded: bool,
    danmaku_engine: Mutex<DanmakuEngine>,
    mask_decoder: Mutex<Option<MaskDecoder>>,
    backend: Arc<dyn PlaybackBackend>,
    speed: Mutex<f32>,
    volume: Mutex<f32>,
    audio_only: AtomicBool,
}

impl PlaybackSessionHandle {
    pub fn clock(&self) -> PlaybackClock {
        self.backend.clock()
    }

    pub fn proxy_video_url(&self) -> Option<&str> {
        self.proxy_video_url.as_deref()
    }

    pub fn proxy_audio_url(&self) -> Option<&str> {
        self.proxy_audio_url.as_deref()
    }

    pub fn hls_master_manifest(&self) -> Option<&str> {
        self.hls_master_manifest.as_deref()
    }

    pub fn danmaku_count(&self) -> usize {
        self.danmaku_count
    }

    pub fn mask_loaded(&self) -> bool {
        self.mask_loaded
    }

    pub fn is_audio_only(&self) -> bool {
        self.audio_only.load(Ordering::Acquire)
    }

    pub async fn play(&self) -> Result<(), PlaybackError> {
        self.backend.play().await
    }

    pub async fn pause(&self) -> Result<(), PlaybackError> {
        self.backend.pause().await
    }

    pub async fn seek_ms(&self, position_ms: u64) -> Result<(), PlaybackError> {
        self.backend.seek_to(position_ms).await?;
        let clamped = position_ms.min(u64::from(u32::MAX)) as u32;
        let mut engine = self.danmaku_engine.lock().unwrap_or_else(|e| e.into_inner());
        let _ = engine.seek(clamped);
        Ok(())
    }

    pub async fn set_speed(&self, rate: f32) -> Result<(), PlaybackError> {
        let clamped = rate.clamp(0.25, 4.0);
        self.backend.set_rate(clamped).await?;
        *self.speed.lock().unwrap_or_else(|e| e.into_inner()) = clamped;
        Ok(())
    }

    pub async fn set_volume(&self, volume: f32) -> Result<(), PlaybackError> {
        let clamped = volume.clamp(0.0, 1.0);
        self.backend.set_volume(clamped).await?;
        *self.volume.lock().unwrap_or_else(|e| e.into_inner()) = clamped;
        Ok(())
    }

    pub fn set_audio_only(&self, enabled: bool) {
        self.audio_only.store(enabled, Ordering::Release);
    }

    pub fn step_danmaku(&self, playhead_ms: u64) -> Result<Vec<DanmakuPlacement>, ZigError> {
        let clamped = playhead_ms.min(u64::from(u32::MAX)) as u32;
        let mut engine = self.danmaku_engine.lock().unwrap_or_else(|e| e.into_inner());
        engine.step(clamped)
    }

    pub fn step_mask(
        &self,
        playhead_ms: u64,
        width: u32,
        height: u32,
    ) -> Result<Option<Vec<u8>>, ZigError> {
        let clamped = playhead_ms.min(u64::from(u32::MAX)) as u32;
        let mut guard = self.mask_decoder.lock().unwrap_or_else(|e| e.into_inner());
        let Some(decoder) = guard.as_mut() else {
            return Ok(None);
        };
        let mut alpha = vec![0u8; (width as usize).saturating_mul(height as usize)];
        let active = decoder.rasterize_at(clamped, width, height, &mut alpha)?;
        if active {
            Ok(Some(alpha))
        } else {
            Ok(None)
        }
    }

    pub async fn diagnostics_summary(&self) -> PlaybackSessionDiagnostics {
        let buffered = match self.video_stream_id.as_deref() {
            Some(stream_id) => self
                .proxy
                .stream_ring_stats(stream_id)
                .await
                .map_or(0, |stats| stats.buffered_bytes),
            None => 0,
        };
        PlaybackSessionDiagnostics {
            bvid: self.bvid.clone(),
            cid: self.cid,
            quality: self.quality,
            video_codec: self.video_codec.clone(),
            audio_codec: self.audio_codec.clone(),
            proxy_video_url: self.proxy_video_url.clone(),
            proxy_audio_url: self.proxy_audio_url.clone(),
            hls_master_manifest: self.hls_master_manifest.clone(),
            danmaku_count: self.danmaku_count,
            mask_loaded: self.mask_loaded,
            video_ring_buffered_bytes: buffered,
            playhead_ms: self.backend.clock().position_ms(),
            speed: *self.speed.lock().unwrap_or_else(|e| e.into_inner()),
            volume: *self.volume.lock().unwrap_or_else(|e| e.into_inner()),
            audio_only: self.is_audio_only(),
        }
    }

    pub async fn stop(&self) -> Result<(), PlaybackError> {
        let res = self.backend.stop().await;
        if let Some(ref stream_id) = self.video_stream_id {
            self.proxy.unregister_stream(stream_id).await;
        }
        if let Some(ref stream_id) = self.audio_stream_id {
            self.proxy.unregister_stream(stream_id).await;
        }
        res
    }
}

#[derive(Clone)]
pub struct PlaybackSessionOrchestrator {
    player: PlayerClient,
    danmaku: DanmakuClient,
    proxy: Arc<LoopbackProxy>,
    backend: Arc<dyn PlaybackBackend>,
}

impl PlaybackSessionOrchestrator {
    pub fn new(
        player: PlayerClient,
        danmaku: DanmakuClient,
        proxy: Arc<LoopbackProxy>,
        backend: Arc<dyn PlaybackBackend>,
    ) -> Self {
        Self {
            player,
            danmaku,
            proxy,
            backend,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn open_video(
        &self,
        bvid: &str,
        aid: u64,
        cid: u64,
        title: &str,
        artist: &str,
        opts: PlaybackSessionOptions,
    ) -> Result<PlaybackSessionHandle, CoreError> {
        let playurl = self.player.fetch_playurl(bvid, cid, opts.preferred_qn).await?;

        let mut video_stream_id = None;
        let mut audio_stream_id = None;
        let mut proxy_video_url = None;
        let mut proxy_audio_url = None;
        let mut video_codec = String::new();
        let mut audio_codec = String::new();
        let mut hls_master_manifest = None;

        if let Some(video) =
            select_best_video_stream(&playurl.dash_video, opts.preferred_qn, &opts.decode_config.codec_priority)
        {
            let vid_id = format!("v_{cid}_{}", video.id);
            let vid_url = self
                .proxy
                .register_stream_with_referer(
                    &vid_id,
                    "video.m4s",
                    video.base_url.clone(),
                    video.backup_urls.clone(),
                    if video.mime_type.is_empty() {
                        "video/mp4".to_string()
                    } else {
                        video.mime_type.clone()
                    },
                    opts.force_bilibili_referer,
                )
                .await?;
            video_codec = video.codecs.clone();

            let selected_audio = select_best_audio_stream(&playurl.dash_audio);
            let mut audio_renditions = Vec::new();
            let mut audio_media_manifest = None;
            if let Some(audio) = selected_audio {
                let aud_id = format!("a_{cid}_{}", audio.id);
                let aud_url = self
                    .proxy
                    .register_stream_with_referer(
                        &aud_id,
                        "audio.m4s",
                        audio.base_url.clone(),
                        audio.backup_urls.clone(),
                        if audio.mime_type.is_empty() {
                            "audio/mp4".to_string()
                        } else {
                            audio.mime_type.clone()
                        },
                        opts.force_bilibili_referer,
                    )
                    .await?;
                audio_codec = audio.codecs.clone();
                if let (Some(init), Some(index)) = (audio.init_range, audio.index_range) {
                    audio_media_manifest = Some(generate_ios_fmp4_hls_media(
                        &aud_url,
                        init,
                        index,
                        None,
                        opts.duration_secs,
                    ));
                    audio_renditions.push(HlsAudioRendition {
                        group_id: "audio",
                        name: "Default",
                        language: "zh",
                        playlist_url: "audio.m3u8",
                        is_default: true,
                    });
                }
                audio_stream_id = Some(aud_id);
                proxy_audio_url = Some(aud_url);
            }

            if let (Some(init), Some(index)) = (video.init_range, video.index_range) {
                let _video_media =
                    generate_ios_fmp4_hls_media(&vid_url, init, index, None, opts.duration_secs);
                let codecs = if audio_codec.is_empty() {
                    video_codec.clone()
                } else {
                    format!("{video_codec},{audio_codec}")
                };
                let audio_group = if audio_media_manifest.is_some() {
                    Some("audio")
                } else {
                    None
                };
                hls_master_manifest = Some(generate_ios_fmp4_hls_master(
                    &[HlsVariant {
                        bandwidth: video.bandwidth,
                        width: video.width,
                        height: video.height,
                        codecs: &codecs,
                        playlist_url: "video.m3u8",
                        audio_group,
                    }],
                    &audio_renditions,
                ));
            }

            video_stream_id = Some(vid_id);
            proxy_video_url = Some(vid_url);
        } else if let Some(first_durl) = playurl.durl_urls.first() {
            let vid_id = format!("d_{cid}");
            let vid_url = self
                .proxy
                .register_stream_with_referer(
                    &vid_id,
                    "stream.mp4",
                    first_durl.clone(),
                    playurl.durl_urls.iter().skip(1).cloned().collect(),
                    "video/mp4".to_string(),
                    opts.force_bilibili_referer,
                )
                .await?;
            video_stream_id = Some(vid_id);
            proxy_video_url = Some(vid_url);
            video_codec = "durl".to_string();
        } else {
            return Err(CoreError::Playback(
                "playurl returned neither DASH nor durl streams".to_string(),
            ));
        }

        let mut engine = DanmakuEngine::new()
            .map_err(|err| CoreError::Danmaku(format!("danmaku engine init failed: {err}")))?;
        engine
            .configure(opts.danmaku_viewport)
            .map_err(|err| CoreError::Danmaku(format!("danmaku viewport invalid: {err}")))?;

        let mut danmaku_count = 0usize;
        if opts.load_danmaku {
            if let Ok(parsed) = self.danmaku.fetch_danmaku_list(cid).await {
                let inputs = to_zig_danmaku_inputs(&parsed, opts.danmaku_font_scale);
                danmaku_count = inputs.len();
                let _ = engine.load(&inputs);
            }
        }

        let mask_decoder = if opts.load_mask {
            self.load_mask_best_effort(aid, cid).await
        } else {
            None
        };
        let mask_loaded = mask_decoder.is_some();

        let source = PlaybackSource {
            video_url: proxy_video_url.clone().unwrap_or_default(),
            audio_url: proxy_audio_url.clone(),
            hls_manifest_url: None,
            start_position_ms: 0,
            title: title.to_string(),
            artist: artist.to_string(),
            cover_url: None,
        };
        self.backend
            .load(source)
            .await
            .map_err(|err| CoreError::Playback(err.to_string()))?;

        Ok(PlaybackSessionHandle {
            bvid: bvid.to_string(),
            cid,
            quality: playurl.quality,
            video_codec,
            audio_codec,
            proxy: self.proxy.clone(),
            video_stream_id,
            audio_stream_id,
            proxy_video_url,
            proxy_audio_url,
            hls_master_manifest,
            danmaku_count,
            mask_loaded,
            danmaku_engine: Mutex::new(engine),
            mask_decoder: Mutex::new(mask_decoder),
            backend: self.backend.clone(),
            speed: Mutex::new(1.0),
            volume: Mutex::new(1.0),
            audio_only: AtomicBool::new(opts.decode_config.audio_only),
        })
    }

    async fn load_mask_best_effort(&self, aid: u64, cid: u64) -> Option<MaskDecoder> {
        let asset = self.danmaku.fetch_mask_for_video(aid, cid).await.ok()??;
        let mut decoder = MaskDecoder::new().ok()?;
        decoder.load(asset.format, &asset.bytes).ok()?;
        Some(decoder)
    }
}
