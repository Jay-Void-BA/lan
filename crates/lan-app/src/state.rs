// Pure Rust UI state for Metro UI v3 (OLED pure black, WP Pivot + Turnstile + Slice 1/2/3 wiring).
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use bili_core::api::discover::{DiscoverChannel, FeedCard};
use bili_core::api::player::{CommentItem, CommentSortMode, VideoDetail};
use bili_core::api::search::HotSearchWord;
use bili_core::auth::QrCodeChallenge;
use makepad_widgets::Texture;

#[allow(dead_code)]
pub const CHANNELS: [DiscoverChannel; 4] = [
    DiscoverChannel::Recommend,
    DiscoverChannel::Popular,
    DiscoverChannel::Partition,
    DiscoverChannel::Live,
];

pub const MAX_COVER_CACHE_ENTRIES: usize = 120;
pub const SPEED_OPTIONS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const QUALITY_OPTIONS: [&str; 5] = ["4K", "1080P60", "1080P", "720P", "360P"];
pub const ASPECT_OPTIONS: [&str; 3] = ["适应", "铺满", "16:9"];
pub const TIMER_OPTIONS: [&str; 4] = ["关", "播完当前", "15分", "30分"];
pub const DM_OPACITY_OPTIONS: [f32; 4] = [0.5, 0.75, 0.9, 1.0];
pub const DM_AREA_OPTIONS: [&str; 3] = ["1/4屏", "半屏", "满屏"];
pub const DM_AREA_RATIOS: [f32; 3] = [0.28, 0.56, 0.85];
pub const DM_FONT_OPTIONS: [&str; 3] = ["小", "标准", "大"];
pub const DM_FONT_PX: [f32; 3] = [12.0, 13.5, 15.5];
pub const CODEC_OPTIONS: [&str; 3] = ["AV1", "HEVC", "AVC"];
pub const SUBTITLE_OPTIONS: [&str; 3] = ["关", "中文 AI", "双语"];
pub const DM_SWATCH_HEX: [u32; 5] = [0xFFFFFF, 0x38BDF8, 0xFFD54F, 0xFF7043, 0x81C784];

/// Top-level Pivot pages including Negative-1 full-screen Story.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RootPivot {
    Story,
    #[default]
    Discover,
    Dynamic,
    Library,
    Profile,
}

impl RootPivot {
    pub fn index(self) -> isize {
        match self {
            Self::Story => -1,
            Self::Discover => 0,
            Self::Dynamic => 1,
            Self::Library => 2,
            Self::Profile => 3,
        }
    }

    pub fn from_index(idx: isize) -> Self {
        match idx {
            i if i <= -1 => Self::Story,
            0 => Self::Discover,
            1 => Self::Dynamic,
            2 => Self::Library,
            _ => Self::Profile,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OverlayPage {
    #[default]
    None,
    Settings,
    Player,
    Search,
    Login,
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
    pub fn empty_heading(self) -> &'static str {
        match self {
            Self::History => "暂无观看历史",
            Self::Bangumi => "暂无追番记录",
            Self::Favorites => "暂无收藏内容",
            Self::Offline => "暂无离线缓存",
        }
    }

    pub fn empty_hint(self) -> &'static str {
        match self {
            Self::History => "播放过的视频会按时间顺序记录在这里",
            Self::Bangumi => "登录后同步追番与追剧进度",
            Self::Favorites => "登录后查看默认收藏夹与自建合集",
            Self::Offline => "离线缓存将在后续版本开放管理",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayerTab {
    #[default]
    Intro,
    Comments,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayerL2Tab {
    #[default]
    Playback,
    Danmaku,
    Quality,
    Tools,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayerSheet {
    #[default]
    None,
    L2,
    Replies,
    Composer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayerHudKind {
    #[default]
    None,
    Brightness,
    Volume,
    Seek,
    HoldSpeed,
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub turnstile_3d: bool,
    pub search_auto_hide: bool,
    pub landscape_top_social: bool,
    pub double_back_exit: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            turnstile_3d: true,
            search_auto_hide: true,
            landscape_top_social: true,
            double_back_exit: true,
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

#[derive(Clone, Debug, Default)]
pub struct SearchState {
    pub query: String,
    pub hot_words: Vec<HotSearchWord>,
    pub hot_loading: bool,
    pub hot_requested: bool,
    pub results: Vec<FeedCard>,
    pub searching: bool,
    pub searched_keyword: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DanmakuOverlayLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub color_rgb: u32,
    pub alpha: f32,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub active_card: Option<FeedCard>,
    pub detail: Option<VideoDetail>,
    pub detail_loading: bool,
    pub comments: Vec<CommentItem>,
    pub comments_loading: bool,
    pub comment_sort: CommentSortMode,
    pub active_tab: PlayerTab,
    pub playing: bool,
    pub playhead_ms: u32,
    pub duration_ms: u32,
    pub danmaku_enabled: bool,
    pub anti_occlusion: bool,
    pub speed_idx: usize,
    pub quality_idx: usize,
    pub aspect_idx: usize,
    pub sleep_timer_idx: usize,
    pub remember_speed: bool,
    pub bg_audio: bool,
    pub dm_opacity_idx: usize,
    pub dm_area_idx: usize,
    pub dm_font_idx: usize,
    pub codec_idx: usize,
    pub subtitle_idx: usize,
    pub mirrored: bool,
    pub wifi_only: bool,
    pub brightness_pct: f32,
    pub volume_pct: f32,
    pub hud_kind: PlayerHudKind,
    pub hud_label: String,
    pub hud_ratio: f32,
    pub hold_2x: bool,
    pub sheet: PlayerSheet,
    pub l2_tab: PlayerL2Tab,
    pub nested_root: Option<CommentItem>,
    pub nested_replies: Vec<CommentItem>,
    pub nested_loading: bool,
    pub danmaku_draft: String,
    pub dm_swatch_idx: usize,
    pub pending_dm_after_login: bool,
    pub audio_only: bool,
    pub controls_visible: bool,
    pub liked: bool,
    pub coined: bool,
    pub faved: bool,
    pub followed: bool,
    pub selected_part: usize,
    pub danmaku_lines: Vec<DanmakuOverlayLine>,
    pub danmaku_texts: Vec<String>,
    pub error: Option<String>,
    pub preview_pending_first_card: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            active_card: None,
            detail: None,
            detail_loading: false,
            comments: Vec::new(),
            comments_loading: false,
            comment_sort: CommentSortMode::Hot,
            active_tab: PlayerTab::Intro,
            playing: true,
            playhead_ms: 42_000,
            duration_ms: 180_000,
            danmaku_enabled: true,
            anti_occlusion: true,
            speed_idx: 2,
            quality_idx: 2,
            aspect_idx: 0,
            sleep_timer_idx: 0,
            remember_speed: true,
            bg_audio: true,
            dm_opacity_idx: 2,
            dm_area_idx: 1,
            dm_font_idx: 1,
            codec_idx: 1,
            subtitle_idx: 0,
            mirrored: false,
            wifi_only: false,
            brightness_pct: 82.0,
            volume_pct: 64.0,
            hud_kind: PlayerHudKind::None,
            hud_label: String::new(),
            hud_ratio: 0.72,
            hold_2x: false,
            sheet: PlayerSheet::None,
            l2_tab: PlayerL2Tab::Playback,
            nested_root: None,
            nested_replies: Vec::new(),
            nested_loading: false,
            danmaku_draft: String::new(),
            dm_swatch_idx: 0,
            pending_dm_after_login: false,
            audio_only: false,
            controls_visible: true,
            liked: false,
            coined: false,
            faved: false,
            followed: false,
            selected_part: 0,
            danmaku_lines: Vec::new(),
            danmaku_texts: Vec::new(),
            error: None,
            preview_pending_first_card: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AuthState {
    pub logged_in_name: Option<String>,
    pub logged_in_mid: Option<u64>,
    pub qr_challenge: Option<QrCodeChallenge>,
    pub qr_status_text: String,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Clone, Debug)]
pub struct StoryState {
    pub index: usize,
    pub liked: bool,
    pub faved: bool,
    #[allow(dead_code)]
    pub playing: bool,
    pub progress: f32,
}

impl Default for StoryState {
    fn default() -> Self {
        Self {
            index: 0,
            liked: false,
            faved: false,
            playing: true,
            progress: 0.34,
        }
    }
}

#[derive(Clone, Debug)]
pub enum UiIntent {
    RetryChannel(DiscoverChannel),
    LoadMore(DiscoverChannel),
    RequestCover(String),
    OpenVideo(FeedCard),
    FeedScrollDelta(f64),
    ToggleLikeComment(u64),
    OpenNestedReplies(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewPage {
    Discover,
    Story,
    Dynamic,
    Library,
    Profile,
    Settings,
    Player,
    Search,
    Login,
}

#[derive(Clone, Debug)]
pub struct PreviewConfig {
    pub page: PreviewPage,
    pub channel: DiscoverChannel,
    pub turnstile_deg: Option<f32>,
    pub simulate_safe_area: bool,
    pub player_sheet: PlayerSheet,
    pub player_hud: PlayerHudKind,
}

impl PreviewConfig {
    pub fn from_env() -> Self {
        let page = match std::env::var("LAN_PREVIEW_PAGE").ok().as_deref() {
            Some("story") => PreviewPage::Story,
            Some("dynamic") => PreviewPage::Dynamic,
            Some("library") => PreviewPage::Library,
            Some("profile") => PreviewPage::Profile,
            Some("settings") => PreviewPage::Settings,
            Some("player") => PreviewPage::Player,
            Some("search") => PreviewPage::Search,
            Some("login") => PreviewPage::Login,
            _ => PreviewPage::Discover,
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
        let player_sheet = match std::env::var("LAN_PREVIEW_PLAYER_SHEET").ok().as_deref() {
            Some("l2") => PlayerSheet::L2,
            Some("replies") => PlayerSheet::Replies,
            Some("composer") => PlayerSheet::Composer,
            _ => PlayerSheet::None,
        };
        let player_hud = match std::env::var("LAN_PREVIEW_PLAYER_HUD").ok().as_deref() {
            Some("seek") => PlayerHudKind::Seek,
            Some("brightness") => PlayerHudKind::Brightness,
            _ => PlayerHudKind::None,
        };
        Self {
            page,
            channel,
            turnstile_deg,
            simulate_safe_area,
            player_sheet,
            player_hud,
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
    pub active_pivot: RootPivot,
    pub overlay: OverlayPage,
    pub active_channel: DiscoverChannel,
    pub library_segment: LibrarySegment,
    pub settings: SettingsState,
    pub search: SearchState,
    pub player: PlayerState,
    pub auth: AuthState,
    pub story: StoryState,
    pub feeds: [ChannelFeedState; 4],
    pub covers: HashMap<String, CachedCoverTextures>,
    pub cover_order: VecDeque<String>,
    pub in_flight_covers: HashSet<String>,
    pub failed_covers: HashSet<String>,
    pub pending_intents: Vec<UiIntent>,
    pub viewport_width: f64,
    pub viewport_height: f64,
    pub safe_top: f64,
    pub safe_bottom: f64,
    pub card_cover_height: f64,
    pub player_stage_height: f64,
    pub simulate_safe_area: bool,
    pub search_dock_tucked: bool,
    pub toast_message: Option<String>,
    pub toast_until: Option<Instant>,
    pub exit_toast_until: Option<Instant>,
    pub zig_ring_ok: bool,
    pub zig_danmaku_ok: bool,
    pub zig_status_text: String,
    pub preview_locked: bool,
    pub history_cards: Vec<FeedCard>,
}

impl Default for AppState {
    fn default() -> Self {
        let (win_w, win_h) = parse_preview_window_size();
        Self {
            active_pivot: RootPivot::Discover,
            overlay: OverlayPage::None,
            active_channel: DiscoverChannel::Recommend,
            library_segment: LibrarySegment::History,
            settings: SettingsState::default(),
            search: SearchState::default(),
            player: PlayerState::default(),
            auth: AuthState::default(),
            story: StoryState::default(),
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
            viewport_height: win_h,
            safe_top: 0.0,
            safe_bottom: 0.0,
            card_cover_height: compute_cover_height(win_w),
            player_stage_height: compute_player_stage_height(win_w),
            simulate_safe_area: false,
            search_dock_tucked: false,
            toast_message: None,
            toast_until: None,
            exit_toast_until: None,
            zig_ring_ok: false,
            zig_danmaku_ok: false,
            zig_status_text: "底层引擎初始化中".to_string(),
            preview_locked: false,
            history_cards: Vec::new(),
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

    pub fn insert_cover(&mut self, url: String, tex: CachedCoverTextures) {
        if let std::collections::hash_map::Entry::Occupied(mut e) = self.covers.entry(url.clone()) {
            e.insert(tex);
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

    pub fn record_history(&mut self, card: &FeedCard) {
        self.history_cards.retain(|c| c.id != card.id);
        self.history_cards.insert(0, card.clone());
        if self.history_cards.len() > 40 {
            self.history_cards.truncate(40);
        }
    }
}

/// 16:10 cover height matching Demo 2 (`padding: 12px` each side, `8px` column gap).
pub fn compute_cover_height(viewport_width: f64) -> f64 {
    let col_w = ((viewport_width - 32.0) * 0.5).max(120.0);
    (col_w * 10.0 / 16.0).round()
}

pub fn compute_player_stage_height(viewport_width: f64) -> f64 {
    (viewport_width * 9.0 / 16.0).round().max(180.0)
}

pub fn fallback_preview_card() -> FeedCard {
    FeedCard {
        id: "BV1LANPREVIEW".to_string(),
        bvid: String::new(),
        aid: 0,
        cid: 0,
        title: "深入理解纯黑 OLED 排版与 Metro 动效曲线的设计取舍".to_string(),
        up_name: "岚客户端实验室".to_string(),
        up_mid: 0,
        cover_url: String::new(),
        duration_secs: 768,
        view_count: 142_800,
        danmaku_count: 864,
        pubdate_ts: 0,
        badge: "设计".to_string(),
        is_live: false,
        online_count: 0,
        room_id: 0,
    }
}

pub fn fallback_hot_words() -> Vec<HotSearchWord> {
    [
        "纪录片",
        "Rust 异步",
        "音乐现场",
        "数码评测",
        "独立游戏",
        "动画短片",
    ]
    .iter()
    .enumerate()
    .map(|(i, word)| HotSearchWord {
        keyword: (*word).to_string(),
        show_name: (*word).to_string(),
        is_hot: i < 2,
    })
    .collect()
}

pub fn fallback_comments() -> Vec<CommentItem> {
    vec![
        CommentItem {
            rpid: 1,
            mid: 1001,
            uname: "极简控".to_string(),
            message: "纯黑底色配细字重确实干净，没有多余胶囊边框观感舒服很多。".to_string(),
            like_count: 328,
            ctime: 0,
            reply_count: 12,
            sub_replies: Vec::new(),
        },
        CommentItem {
            rpid: 2,
            mid: 1002,
            uname: "帧率观察员".to_string(),
            message: "3D 翻页动效切进播放器很干脆，滑动中随时可以打断回来。".to_string(),
            like_count: 184,
            ctime: 0,
            reply_count: 5,
            sub_replies: Vec::new(),
        },
        CommentItem {
            rpid: 3,
            mid: 1003,
            uname: "弹幕研究员".to_string(),
            message: "底层 Zig 排布引擎接进来之后，密度高也不容易叠在一起。".to_string(),
            like_count: 96,
            ctime: 0,
            reply_count: 2,
            sub_replies: Vec::new(),
        },
    ]
}

pub fn fallback_nested_replies(root: &CommentItem) -> Vec<CommentItem> {
    vec![
        CommentItem {
            rpid: root.rpid.saturating_mul(100) + 1,
            mid: 2001,
            uname: "排版学徒".to_string(),
            message: "同感，纯黑底色去掉多余卡片框之后信息密度和层次都利落很多。".to_string(),
            like_count: 64,
            ctime: 0,
            reply_count: 0,
            sub_replies: Vec::new(),
        },
        CommentItem {
            rpid: root.rpid.saturating_mul(100) + 2,
            mid: 2002,
            uname: "零拷贝观测".to_string(),
            message: "弹幕加了防人物遮挡蒙版之后确实不容易挡住画面主体。".to_string(),
            like_count: 41,
            ctime: 0,
            reply_count: 0,
            sub_replies: Vec::new(),
        },
        CommentItem {
            rpid: root.rpid.saturating_mul(100) + 3,
            mid: 2003,
            uname: "Metro 怀旧党".to_string(),
            message: "3D Turnstile 进出场手感很对味，而且手势随时能打断。".to_string(),
            like_count: 29,
            ctime: 0,
            reply_count: 0,
            sub_replies: Vec::new(),
        },
    ]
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
    for ch in input.chars().filter(|c| *c != '\r' && *c != '\n') {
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

/// Wraps CJK/ASCII card titles into at most 2 explicit lines using display-width units,
/// appending `…` only when the second line overflows.
pub fn wrap_two_lines_cjk(input: &str, max_units_per_line: usize) -> String {
    if max_units_per_line == 0 {
        return String::new();
    }
    let chars: Vec<char> = input
        .chars()
        .filter(|c| *c != '\r' && *c != '\n')
        .collect();
    if chars.is_empty() {
        return String::new();
    }

    let mut line1 = String::new();
    let mut used1 = 0usize;
    let mut idx = 0usize;
    while idx < chars.len() {
        let ch = chars[idx];
        let w = char_display_width(ch);
        if used1 + w > max_units_per_line {
            break;
        }
        line1.push(ch);
        used1 += w;
        idx += 1;
    }

    while idx < chars.len() && chars[idx] == ' ' {
        idx += 1;
    }
    if idx >= chars.len() {
        return line1;
    }

    let mut line2 = String::new();
    let mut used2 = 0usize;
    while idx < chars.len() {
        let ch = chars[idx];
        let w = char_display_width(ch);
        if used2 + w > max_units_per_line {
            // Trim trailing chars as needed so the single ellipsis fits within max_units_per_line.
            while used2 + 2 > max_units_per_line && !line2.is_empty() {
                if let Some(removed) = line2.pop() {
                    used2 = used2.saturating_sub(char_display_width(removed));
                }
            }
            line2.push('…');
            break;
        }
        line2.push(ch);
        used2 += w;
        idx += 1;
    }

    if line2.is_empty() {
        line1
    } else {
        format!("{line1}\n{line2}")
    }
}

pub fn strip_middle_dots(input: &str) -> String {
    input.replace('\u{00B7}', " ")
}

#[cfg(test)]
mod tests {
    use super::wrap_two_lines_cjk;

    #[test]
    fn wrap_two_lines_keeps_short_single_line() {
        assert_eq!(wrap_two_lines_cjk("短标题测试", 20), "短标题测试");
    }

    #[test]
    fn wrap_two_lines_splits_cjk_cleanly() {
        let input = "我吃了香港所有等级的茶餐厅到底有什么区别";
        let wrapped = wrap_two_lines_cjk(input, 20);
        let lines: Vec<&str> = wrapped.split('\n').collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "我吃了香港所有等级的");
        assert_eq!(lines[1], "茶餐厅到底有什么区别");
    }

    #[test]
    fn wrap_two_lines_truncates_third_line_with_ellipsis() {
        let input = "一二三四五六七八九十一二三四五六七八九十多余文字";
        let wrapped = wrap_two_lines_cjk(input, 20);
        let lines: Vec<&str> = wrapped.split('\n').collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert!(!lines[1].contains("多余文字"));
    }

    #[test]
    fn wrap_two_lines_handles_mixed_ascii_and_empty() {
        assert_eq!(wrap_two_lines_cjk("", 20), "");
        assert_eq!(wrap_two_lines_cjk("abc", 0), "");
        let mixed = "Rust 异步编程实战 OLED 纯黑排版全解析指南";
        let wrapped = wrap_two_lines_cjk(mixed, 18);
        assert_eq!(wrapped.lines().count(), 2);
    }
}
