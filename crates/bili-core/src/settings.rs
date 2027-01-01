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

/// Eight canonical settings categories. Everyday user categories come first;
/// the always-visible 「开发者」 engineering category is pinned last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SettingsCategory {
    AppearanceMotion,
    PlaybackHabits,
    DanmakuDisplay,
    DownloadCache,
    AccountPrivacy,
    PluginCenter,
    AboutHelp,
    Developer,
}

impl SettingsCategory {
    /// Ordered list of all 8 settings categories (Developer is always last).
    pub const ALL: [SettingsCategory; 8] = [
        Self::AppearanceMotion,
        Self::PlaybackHabits,
        Self::DanmakuDisplay,
        Self::DownloadCache,
        Self::AccountPrivacy,
        Self::PluginCenter,
        Self::AboutHelp,
        Self::Developer,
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
        subtitle: "界面过渡、动效节奏、减弱动态与字号大小",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::PlaybackHabits,
        title: "播放习惯",
        subtitle: "记住播放速度、长按倍速、最小化到小窗与小窗预览",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::DanmakuDisplay,
        title: "弹幕显示",
        subtitle: "弹幕开关、透明度、显示区域与防挡设置",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::DownloadCache,
        title: "下载与缓存",
        subtitle: "仅在无线网络下载、并发任务数与本地缓存空间",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::AccountPrivacy,
        title: "账号与隐私",
        subtitle: "游客草稿保护与多账号推荐隔离",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::PluginCenter,
        title: "插件中心",
        subtitle: "安装、启用与管理扩展插件",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::AboutHelp,
        title: "帮助与关于",
        subtitle: "版本信息、使用帮助与问题反馈",
    },
    SettingsCategoryMeta {
        category: SettingsCategory::Developer,
        title: "开发者",
        subtitle: "原生桥接模式、编码优先级、音画同步偏移、蓝牙断连软挂起、内核诊断与多账号用途路由诊断",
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
    pub close_video_minimizes_to_bar: bool,
    pub mini_bar_live_video_preview: bool,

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
            close_video_minimizes_to_bar: true,
            mini_bar_live_video_preview: true,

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
