// Pure Rust UI state, preview configuration, and display-width helpers.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet, VecDeque};

use bili_core::api::discover::{DiscoverChannel, FeedCard};
use makepad_widgets::Texture;

use crate::theme::ThemeMode;

pub const CHANNELS: [DiscoverChannel; 4] = [
    DiscoverChannel::Recommend,
    DiscoverChannel::Popular,
    DiscoverChannel::Partition,
    DiscoverChannel::Live,
];

pub const MAX_COVER_CACHE_ENTRIES: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AppPage {
    #[default]
    Discover,
    Dynamic,
    Library,
    Profile,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibrarySegment {
    #[default]
    History,
    Bangumi,
    Favorites,
    Offline,
}

impl LibrarySegment {
    pub const ALL: [Self; 4] = [Self::History, Self::Bangumi, Self::Favorites, Self::Offline];

    pub fn title(self) -> &'static str {
        match self {
            Self::History => "历史",
            Self::Bangumi => "追番",
            Self::Favorites => "收藏",
            Self::Offline => "离线",
        }
    }

    pub fn empty_heading(self) -> &'static str {
        match self {
            Self::History => "暂无观看历史",
            Self::Bangumi => "暂无追番记录",
            Self::Favorites => "暂无收藏夹内容",
            Self::Offline => "暂无离线缓存",
        }
    }

    pub fn empty_hint(self) -> &'static str {
        match self {
            Self::History => "浏览并播放视频后会在这里自动记录",
            Self::Bangumi => "登录账号后同步你的追番与追剧进度",
            Self::Favorites => "登录账号后查看默认收藏夹与自建合集",
            Self::Offline => "离线缓存将在后续版本开放管理",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MotionMode {
    #[default]
    Turnstile3D,
    ReduceMotion,
}

impl MotionMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Turnstile3D => Self::ReduceMotion,
            Self::ReduceMotion => Self::Turnstile3D,
        }
    }

    pub fn is_reduce(self) -> bool {
        matches!(self, Self::ReduceMotion)
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Turnstile3D => "Metro 3D 翻页（利落可打断）",
            Self::ReduceMotion => "减弱动效（纯淡入淡出）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LandscapeTopBarMode {
    #[default]
    ShowSocialActions,
    MinimalControlsOnly,
}

impl LandscapeTopBarMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::ShowSocialActions => Self::MinimalControlsOnly,
            Self::MinimalControlsOnly => Self::ShowSocialActions,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::ShowSocialActions => "外露赞/币/藏/享（对齐 BiliPai）",
            Self::MinimalControlsOnly => "克制视野（仅播控）",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChannelFeedState {
    pub cards: Vec<FeedCard>,
    pub page: u32,
    pub has_more: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub requested_once: bool,
}

#[derive(Clone)]
pub struct CachedCoverTextures {
    pub main: Texture,
    pub blur: Option<Texture>,
    pub is_portrait: bool,
}

#[derive(Clone, Debug)]
pub enum UiIntent {
    RetryChannel(DiscoverChannel),
    LoadMore(DiscoverChannel),
    RequestCover(String),
    SwipeChannelDelta(f64),
    SwipeChannelCommit(f64),
}

#[derive(Clone, Debug)]
pub struct PreviewConfig {
    pub theme: ThemeMode,
    pub page: AppPage,
    pub channel: DiscoverChannel,
    pub turnstile_deg: Option<f32>,
    pub simulate_safe_area: bool,
}

impl PreviewConfig {
    pub fn from_env() -> Self {
        let theme = match std::env::var("LAN_PREVIEW_THEME").ok().as_deref() {
            Some("light") => ThemeMode::Light,
            _ => ThemeMode::Dark,
        };
        let page = match std::env::var("LAN_PREVIEW_PAGE").ok().as_deref() {
            Some("dynamic") => AppPage::Dynamic,
            Some("library") => AppPage::Library,
            Some("profile") => AppPage::Profile,
            Some("settings") => AppPage::Settings,
            _ => AppPage::Discover,
        };
        let channel = match std::env::var("LAN_PREVIEW_CHANNEL").ok().as_deref() {
            Some("popular") => DiscoverChannel::Popular,
            Some("partition") => DiscoverChannel::Partition,
            Some("live") => DiscoverChannel::Live,
            _ => DiscoverChannel::Recommend,
        };
        let turnstile_deg = std::env::var("LAN_PREVIEW_TURNSTILE_DEG")
            .ok()
            .and_then(|v| v.parse::<f32>().ok());
        let simulate_safe_area = matches!(
            std::env::var("LAN_SIMULATE_SAFE_AREA").ok().as_deref(),
            Some("1") | Some("true")
        );
        Self {
            theme,
            page,
            channel,
            turnstile_deg,
            simulate_safe_area,
        }
    }
}

pub fn parse_preview_window_size() -> (f64, f64) {
    if let Ok(raw) = std::env::var("LAN_PREVIEW_SIZE") {
        let mut parts = raw.split('x');
        if let (Some(w), Some(h)) = (parts.next(), parts.next()) {
            if let (Ok(wf), Ok(hf)) = (w.trim().parse::<f64>(), h.trim().parse::<f64>()) {
                if wf >= 240.0 && hf >= 400.0 {
                    return (wf, hf);
                }
            }
        }
    }
    (390.0, 844.0)
}

pub struct AppState {
    pub theme: ThemeMode,
    pub active_page: AppPage,
    pub last_root_page: AppPage,
    pub active_channel: DiscoverChannel,
    pub library_segment: LibrarySegment,
    pub motion_mode: MotionMode,
    pub landscape_top_bar: LandscapeTopBarMode,
    pub mini_audio_active: bool,
    pub story_banner_visible: bool,
    pub toast_message: Option<String>,
    pub feeds: [ChannelFeedState; 4],
    pub covers: HashMap<String, CachedCoverTextures>,
    pub cover_order: VecDeque<String>,
    pub in_flight_covers: HashSet<String>,
    pub failed_covers: HashSet<String>,
    pub pending_intents: Vec<UiIntent>,
    pub viewport_width: f64,
    pub safe_top: f64,
    pub safe_bottom: f64,
    pub card_cover_height: f64,
    pub pivot_bounce_offset: f64,
    pub pivot_bounce_target: f64,
    pub zig_status_text: String,
    pub zig_ok: bool,
    pub simulate_safe_area: bool,
}

impl Default for AppState {
    fn default() -> Self {
        let (win_w, _) = parse_preview_window_size();
        Self {
            theme: ThemeMode::Dark,
            active_page: AppPage::Discover,
            last_root_page: AppPage::Discover,
            active_channel: DiscoverChannel::Recommend,
            library_segment: LibrarySegment::History,
            motion_mode: MotionMode::Turnstile3D,
            landscape_top_bar: LandscapeTopBarMode::ShowSocialActions,
            mini_audio_active: false,
            story_banner_visible: false,
            toast_message: None,
            feeds: [
                ChannelFeedState::default(),
                ChannelFeedState::default(),
                ChannelFeedState::default(),
                ChannelFeedState::default(),
            ],
            covers: HashMap::new(),
            cover_order: VecDeque::new(),
            in_flight_covers: HashSet::new(),
            failed_covers: HashSet::new(),
            pending_intents: Vec::new(),
            viewport_width: win_w,
            safe_top: 0.0,
            safe_bottom: 0.0,
            card_cover_height: compute_cover_height(win_w),
            pivot_bounce_offset: 0.0,
            pivot_bounce_target: 0.0,
            zig_status_text: "等待初始化".to_string(),
            zig_ok: false,
            simulate_safe_area: false,
        }
    }
}

impl AppState {
    pub fn channel_index(channel: DiscoverChannel) -> usize {
        channel.index()
    }

    pub fn feed(&self, channel: DiscoverChannel) -> &ChannelFeedState {
        &self.feeds[Self::channel_index(channel)]
    }

    pub fn feed_mut(&mut self, channel: DiscoverChannel) -> &mut ChannelFeedState {
        &mut self.feeds[Self::channel_index(channel)]
    }

    pub fn active_feed(&self) -> &ChannelFeedState {
        self.feed(self.active_channel)
    }

    pub fn insert_cover(&mut self, url: String, tex: CachedCoverTextures) {
        if self.covers.contains_key(&url) {
            self.covers.insert(url, tex);
            return;
        }
        while self.cover_order.len() >= MAX_COVER_CACHE_ENTRIES {
            if let Some(evicted) = self.cover_order.pop_front() {
                self.covers.remove(&evicted);
            }
        }
        self.cover_order.push_back(url.clone());
        self.covers.insert(url, tex);
    }
}

pub fn compute_cover_height(viewport_width: f64) -> f64 {
    let col_w = ((viewport_width - 24.0) * 0.5).max(120.0);
    (col_w * 10.0 / 16.0).round()
}

fn char_display_width(c: char) -> usize {
    if c.is_ascii() {
        1
    } else {
        2
    }
}

pub fn truncate_display_width(input: &str, max_units: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    let mut iter = input.chars().peekable();
    while let Some(ch) = iter.next() {
        let w = char_display_width(ch);
        if used + w > max_units {
            if !out.is_empty() {
                out.push('…');
            }
            break;
        }
        out.push(ch);
        used += w;
    }
    out
}

pub fn wrap_title_two_lines(title: &str, max_line_units: usize) -> String {
    let clean: String = title.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    let mut line1 = String::new();
    let mut used1 = 0usize;
    let mut chars = clean.chars().peekable();
    while let Some(&ch) = chars.peek() {
        let w = char_display_width(ch);
        if used1 + w > max_line_units {
            break;
        }
        line1.push(ch);
        used1 += w;
        chars.next();
    }
    let rest: String = chars.collect();
    if rest.is_empty() {
        return line1;
    }
    let line2 = truncate_display_width(rest.trim_start(), max_line_units.saturating_sub(1));
    if line2.is_empty() {
        line1
    } else {
        format!("{line1}\n{line2}")
    }
}
