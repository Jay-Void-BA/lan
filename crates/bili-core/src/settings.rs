// BiliPai-aligned 8-category settings model and atomic JSON store.
// SPDX-License-Identifier: GPL-3.0-only

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::discover::DiscoverChannel;
use crate::api::dynamic::DynamicFeedFilter;
use crate::error::BiliError;

/// Eight canonical settings categories matching the WP and BiliPai architecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SettingsCategory {
    AppearanceMotion,
    PlaybackNativeBridge,
    DanmakuMask,
    HomeDynamic,
    NavigationGestures,
    AccountPrivacy,
    OfflineCache,
    AboutDiagnostics,
}

impl SettingsCategory {
    /// Ordered list of all 8 settings categories.
    pub const ALL: [SettingsCategory; 8] = [
        Self::AppearanceMotion,
        Self::PlaybackNativeBridge,
        Self::DanmakuMask,
        Self::HomeDynamic,
        Self::NavigationGestures,
        Self::AccountPrivacy,
        Self::OfflineCache,
        Self::AboutDiagnostics,
    ];
}

/// User-facing Chinese category descriptor metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsCategoryMeta {
    pub category: SettingsCategory,
    pub title: &'static str,
    pub subtitle: &'static str,
}

const CATEGORY_DESCRIPTORS: [SettingsCategoryMeta; 8] = [
    SettingsCategoryMeta {
        category: SettingsCategory::AppearanceMotion,
        title: "外观与动效",
        subtitle: "3D 翻转入场、错峰动效、减弱动态与字号缩放",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::PlaybackNativeBridge,
        title: "播放与原生解码",
        subtitle: "零拷贝解码桥接、编码优先级、倍速记忆与蓝牙断连软挂起",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::DanmakuMask,
        title: "弹幕与防挡蒙版",
        subtitle: "Zig 弹幕引擎、人物防挡蒙版、透明度与屏蔽规则",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::HomeDynamic,
        title: "首页与动态",
        subtitle: "发现页搜索栏自动隐藏、默认频道与动态筛选",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::NavigationGestures,
        title: "导航与手势",
        subtitle: "边缘返回防误触区、亮度音量手势、进度拖拽与双击控制",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::AccountPrivacy,
        title: "账号与隐私",
        subtitle: "游客草稿防丢失保护、多账号推荐隔离与会话安全",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::OfflineCache,
        title: "离线缓存",
        subtitle: "仅限无线网络下载、并发任务数与本地缓存配额",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::AboutDiagnostics,
        title: "关于与诊断",
        subtitle: "版本信息、内核状态、网络代理与日志诊断",
    },
];

/// Native playback decode bridge selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NativeBridgeMode {
    #[default]
    Auto,
    AndroidNdkMediaCodec,
    IosAvPlayerMetal,
    PreviewClock,
}

/// Video codec preference ordering for DASH stream selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CodecPriority {
    #[default]
    Av1First,
    HevcFirst,
    AvcOnly,
}

/// Complete user settings model with forward/backward-compatible `#[serde(default)]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LanSettings {
    // 1. Appearance & Motion
    pub turnstile_3d: bool,
    pub launch_stagger: bool,
    pub reduce_motion_override: bool,
    pub font_scale_pct: u16,

    // 2. Playback & Native Bridge
    pub native_bridge_mode: NativeBridgeMode,
    pub codec_priority: CodecPriority,
    pub remember_speed: bool,
    pub long_press_speed_lock: bool,
    pub bt_disconnect_soft_suspend: bool,
    pub landscape_top_bar_social: bool,
    pub av_sync_offset_ms: i32,
    pub background_audio_enabled: bool,
    pub preferred_quality_qn: u32,

    // 3. Danmaku & Mask
    pub danmaku_enabled: bool,
    pub smart_mask_enabled: bool,
    pub opacity_pct: u8,
    pub area_fraction: f32,
    pub font_scale: f32,
    pub speed_scale: f32,
    pub block_scroll: bool,
    pub block_top: bool,
    pub block_bottom: bool,
    pub block_color: bool,

    // 4. Home & Dynamic
    pub discover_auto_hide_search: bool,
    pub default_discover_channel: DiscoverChannel,
    pub dynamic_default_filter: DynamicFeedFilter,

    // 5. Navigation & Gestures
    pub pivot_edge_guard_dp: u16,
    pub player_gesture_brightness_volume: bool,
    pub player_gesture_seek: bool,
    pub double_tap_play_pause: bool,

    // 6. Account & Privacy
    pub guest_draft_preserve_12a: bool,
    pub isolate_recommend_account: bool,

    // 7. Offline Cache
    pub wifi_only_download: bool,
    pub max_concurrent_downloads: u8,
    pub cache_quota_mb: u32,
}

impl Default for LanSettings {
    fn default() -> Self {
        Self {
            // Appearance & Motion
            turnstile_3d: true,
            launch_stagger: true,
            reduce_motion_override: false,
            font_scale_pct: 100,

            // Playback & Native Bridge
            native_bridge_mode: NativeBridgeMode::Auto,
            codec_priority: CodecPriority::Av1First,
            remember_speed: true,
            long_press_speed_lock: true,
            bt_disconnect_soft_suspend: true,
            landscape_top_bar_social: true,
            av_sync_offset_ms: 0,
            background_audio_enabled: true,
            preferred_quality_qn: 80,

            // Danmaku & Mask
            danmaku_enabled: true,
            smart_mask_enabled: true,
            opacity_pct: 85,
            area_fraction: 0.75,
            font_scale: 1.0,
            speed_scale: 1.0,
            block_scroll: false,
            block_top: false,
            block_bottom: false,
            block_color: false,

            // Home & Dynamic
            discover_auto_hide_search: true,
            default_discover_channel: DiscoverChannel::Recommend,
            dynamic_default_filter: DynamicFeedFilter::All,

            // Navigation & Gestures
            pivot_edge_guard_dp: 24,
            player_gesture_brightness_volume: true,
            player_gesture_seek: true,
            double_tap_play_pause: true,

            // Account & Privacy
            guest_draft_preserve_12a: true,
            isolate_recommend_account: false,

            // Offline Cache
            wifi_only_download: true,
            max_concurrent_downloads: 2,
            cache_quota_mb: 2048,
        }
    }
}

impl LanSettings {
    /// Clamps numeric fields into safe documented ranges.
    pub fn normalized(mut self) -> Self {
        self.font_scale_pct = self.font_scale_pct.clamp(100, 150);
        self.av_sync_offset_ms = self.av_sync_offset_ms.clamp(-500, 500);
        self.opacity_pct = self.opacity_pct.clamp(10, 100);
        self.area_fraction = clamp_finite(self.area_fraction, 0.25, 1.0, 0.75);
        self.font_scale = clamp_finite(self.font_scale, 0.5, 2.0, 1.0);
        self.speed_scale = clamp_finite(self.speed_scale, 0.5, 2.0, 1.0);
        self.pivot_edge_guard_dp = self.pivot_edge_guard_dp.min(64);
        self.max_concurrent_downloads = self.max_concurrent_downloads.clamp(1, 3);
        self.cache_quota_mb = self.cache_quota_mb.clamp(256, 65_536);
        self
    }
}

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// Atomic file-backed persistence helper for `LanSettings`.
pub struct SettingsStore;

impl SettingsStore {
    /// Loads `LanSettings` from `path`, returning `LanSettings::default()` if the file does not exist.
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<LanSettings, BiliError> {
        let path = path.as_ref();
        match fs::read(path) {
            Ok(bytes) => {
                let parsed: LanSettings = serde_json::from_slice(&bytes)?;
                Ok(parsed.normalized())
            }
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(LanSettings::default()),
            Err(err) => Err(BiliError::Io(err)),
        }
    }

    /// Atomically persists `settings` to `path` via temp-file write + `sync_all` + rename.
    pub fn save(path: impl AsRef<Path>, settings: &LanSettings) -> Result<(), BiliError> {
        let target = path.as_ref();
        let parent = target.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(dir) = parent {
            fs::create_dir_all(dir)?;
        }

        let normalized = settings.clone().normalized();
        let bytes = serde_json::to_vec_pretty(&normalized)?;

        let file_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("settings.json");
        let tmp_name = format!("{file_name}.tmp.{}", Uuid::new_v4());
        let tmp_path = match parent {
            Some(dir) => dir.join(tmp_name),
            None => PathBuf::from(tmp_name),
        };

        let write_res = (|| -> std::io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp_path);
            return Err(BiliError::Io(err));
        }

        if let Err(err) = fs::rename(&tmp_path, target) {
            let _ = fs::remove_file(&tmp_path);
            return Err(BiliError::Io(err));
        }

        Ok(())
    }

    /// Returns static metadata for all 8 settings categories.
    pub fn category_descriptors() -> &'static [SettingsCategoryMeta] {
        &CATEGORY_DESCRIPTORS
    }
}
