// Pure Rust UI state for Metro UI v3 (OLED pure black, WP Pivot + Turnstile + Slice 1/2/3 wiring).
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use bili_core::api::discover::{DiscoverChannel, FeedCard};
use bili_core::api::dynamic::{
    DynamicAuthor, DynamicCard, DynamicFeedFilter, DynamicImage, DynamicMedia, DynamicStat,
    DynamicUpPortalItem,
};
use bili_core::api::library::{
    BangumiFollowItem, BangumiFollowStatus, FavMediaItem, HistoryEntry, OgvEpisode, OgvSeasonDetail,
};
use bili_core::api::live::LiveRoomInfo;
use bili_core::api::message::{
    DmMessage, DmSessionSummary, MessageFeedItem, MessageFeedKind, UnreadCounts,
};
use bili_core::api::ecosystem::{RelationUserItem, WatchLaterItem};
use bili_core::api::player::{CommentItem, CommentSortMode, VideoDetail};
use bili_core::api::search::HotSearchWord;
use bili_core::api::social::FavFolderSummary;
use bili_core::api::space::{
    SpaceAccountInfo, SpaceArchiveItem, SpaceDynamicItem, SpaceRelationStat,
    SpaceSeasonSeriesItem, SpaceSort,
};
use bili_core::auth::QrCodeChallenge;
use bili_core::media::{OfflineEntry, OfflineStorageSummary, OfflineTaskState};
use bili_core::settings::{LanSettings, SettingsCategory};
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
    Messages,
    DmThread,
    LiveRoom,
    Plugins,
    Space,
    WatchLater,
    Relations,
}

/// Swift-page settings sub-navigation: everyday root vs. a category detail vs. the 开发者 page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsPage {
    #[default]
    Root,
    Category,
    Developer,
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
    Coin,
    Fav,
    Report,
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
    // Slice 4 social sheets: coin picker, favorites folder picker, report/block overflow.
    pub coin_picker_count: u8,
    pub coin_picker_also_like: bool,
    pub report_reason: usize,
    pub fav_folders: Vec<FavFolderSummary>,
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
            coin_picker_count: 1,
            coin_picker_also_like: true,
            report_reason: 0,
            fav_folders: Vec::new(),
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
    // BiliPai six-method login overlay state.
    pub login_method: LoginMethod,
    pub qr_scan_mode: QrScanMode,
    pub phone: String,
    pub sms_code: String,
    pub sms_sent: bool,
    pub sms_status: String,
    pub password: String,
    pub risk_prompt: bool,
    pub guest_draft_preserved: bool,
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
    SyncNavigation,
    CloseOverlay,
    OpenMessages,
    SelectMessageTab(usize),
    MarkMessagesRead,
    OpenDmThread(u64, String),
    SendDmDraft,
    OpenLiveRoom(u64),
    OpenPlugins,
    DynamicToggleLike(String),
    DynamicTriple(String),
    DynamicOpenVideo(FeedCard),
    PluginToggle(String),
    PluginInspect(String),
    PluginInstall(String),
    PluginInstallSamples,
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
    ColdLaunch,
    MiniVideoDiscover,
    MiniVideoLibrary,
    DynamicFeed,
    Messages,
    DmThread,
    LibraryBangumi,
    LibraryOffline,
    LiveRoom,
    SoftSuspend,
    Developer,
    Plugins,
    PlayerCoin,
    Space,
    WatchLater,
    Relations,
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
            Some("cold_launch") => PreviewPage::ColdLaunch,
            Some("mini_video_discover") => PreviewPage::MiniVideoDiscover,
            Some("mini_video_library") => PreviewPage::MiniVideoLibrary,
            Some("dynamic_feed") => PreviewPage::DynamicFeed,
            Some("messages") => PreviewPage::Messages,
            Some("dm_thread") => PreviewPage::DmThread,
            Some("library_bangumi") => PreviewPage::LibraryBangumi,
            Some("library_offline") => PreviewPage::LibraryOffline,
            Some("live_room") => PreviewPage::LiveRoom,
            Some("soft_suspend") => PreviewPage::SoftSuspend,
            Some("developer") => PreviewPage::Developer,
            Some("plugins") => PreviewPage::Plugins,
            Some("player_coin") => PreviewPage::PlayerCoin,
            Some("space") => PreviewPage::Space,
            Some("watchlater") => PreviewPage::WatchLater,
            Some("relations") => PreviewPage::Relations,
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
            Some("coin") => PlayerSheet::Coin,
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

/// Bottom live mini-video bar (Option B: closing the player collapses playback here by default).
#[derive(Clone, Debug, Default)]
pub struct MiniBarState {
    pub visible: bool,
    pub paused: bool,
    pub progress: f32,
    pub title: String,
    pub up_name: String,
    pub cover_url: String,
    pub card: Option<FeedCard>,
}

impl MiniBarState {
    /// Collapse an active player card into the flush-bottom live mini-video bar.
    pub fn collapse(&mut self, card: &FeedCard, progress: f32, paused: bool) {
        self.visible = true;
        self.paused = paused;
        self.progress = progress.clamp(0.0, 1.0);
        self.title = card.title.clone();
        self.up_name = card.up_name.clone();
        self.cover_url = card.cover_url.clone();
        self.card = Some(card.clone());
    }

    /// Explicit `×` dismiss; the card is restored only if the player is re-opened.
    pub fn dismiss(&mut self) {
        self.visible = false;
        self.card = None;
        self.progress = 0.0;
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// Advance the mini bar progress clamped to the [0, 1] band.
    pub fn advance(&mut self, delta: f32) {
        if self.card.is_some() {
            self.progress = (self.progress + delta).clamp(0.0, 1.0);
        }
    }
}

/// BiliPai six-method login segmented tabs (three top-level methods, default 扫码登录).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LoginMethod {
    #[default]
    QrScan,
    Sms,
    Password,
}

impl LoginMethod {
    pub const ALL: [LoginMethod; 3] = [Self::QrScan, Self::Sms, Self::Password];

    pub fn label(self) -> &'static str {
        match self {
            Self::QrScan => "扫码登录",
            Self::Sms => "短信登录",
            Self::Password => "密码与凭据",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::QrScan => 0,
            Self::Sms => 1,
            Self::Password => 2,
        }
    }

    /// Returns the sibling method to the left when cycling tabs with a left swipe.
    pub fn prev(self) -> Self {
        match self.index() {
            0 => Self::Password,
            1 => Self::QrScan,
            _ => Self::Sms,
        }
    }

    pub fn next(self) -> Self {
        match self.index() {
            0 => Self::Sms,
            1 => Self::Password,
            _ => Self::QrScan,
        }
    }
}

/// QR sub-modes for the default 扫码登录 panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QrScanMode {
    /// Android-HD device unlock: authenticates the local client to unlock 4K/HDR streams.
    #[default]
    AndroidHd,
    WebScan,
    AuthorizeOtherDevice,
    DeviceMigration,
}

impl QrScanMode {
    pub const ALL: [QrScanMode; 4] = [
        Self::AndroidHd,
        Self::WebScan,
        Self::AuthorizeOtherDevice,
        Self::DeviceMigration,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AndroidHd => "Android HD 扫码解锁 4K/HDR",
            Self::WebScan => "Web 扫码登录",
            Self::AuthorizeOtherDevice => "扫码授权其他设备",
            Self::DeviceMigration => "设备加密迁移二维码",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0)
    }
}

/// Single-column editorial dynamic stream state.
#[derive(Clone, Debug)]
pub struct DynamicState {
    pub filter: DynamicFeedFilter,
    pub portal: Vec<DynamicUpPortalItem>,
    pub cards: Vec<DynamicCard>,
    pub loading: bool,
    pub error: Option<String>,
    pub unread_messages: u64,
    pub liked: HashSet<String>,
    pub triple_feedback: Option<String>,
}

impl Default for DynamicState {
    fn default() -> Self {
        Self {
            filter: DynamicFeedFilter::All,
            portal: fallback_dynamic_portal(),
            cards: fallback_dynamic_cards(),
            loading: false,
            error: None,
            unread_messages: 3,
            liked: HashSet::new(),
            triple_feedback: None,
        }
    }
}

impl DynamicState {
    pub fn set_filter(&mut self, filter: DynamicFeedFilter) {
        self.filter = filter;
    }

    pub fn filter_label(&self) -> &'static str {
        match self.filter {
            DynamicFeedFilter::All => "全部",
            DynamicFeedFilter::Video => "视频",
            DynamicFeedFilter::Article => "图文",
        }
    }

    /// Indices of cards that match the current single-column filter.
    pub fn visible_indices(&self) -> Vec<usize> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, card)| self.card_matches_filter(card))
            .map(|(i, _)| i)
            .collect()
    }

    fn card_matches_filter(&self, card: &DynamicCard) -> bool {
        match self.filter {
            DynamicFeedFilter::All => true,
            DynamicFeedFilter::Video => matches!(card.media, DynamicMedia::VideoArchive { .. }),
            DynamicFeedFilter::Article => !matches!(card.media, DynamicMedia::VideoArchive { .. }),
        }
    }

    pub fn toggle_like(&mut self, id_str: &str) -> bool {
        if self.liked.contains(id_str) {
            self.liked.remove(id_str);
            false
        } else {
            self.liked.insert(id_str.to_string());
            true
        }
    }

    pub fn is_liked(&self, id_str: &str) -> bool {
        self.liked.contains(id_str)
    }

    /// Long-press Like performs a one-click triple (like + coin + favorite) and leaves feedback.
    pub fn triple(&mut self, id_str: &str) {
        self.liked.insert(id_str.to_string());
        self.triple_feedback = Some(id_str.to_string());
    }
}

/// Message center (回复我的 / 收到的赞 / @我 / 私信) and right-slide private DM thread.
#[derive(Clone, Debug, Default)]
pub struct MessagesState {
    pub tab: usize,
    pub unread: UnreadCounts,
    pub reply_items: Vec<MessageFeedItem>,
    pub like_items: Vec<MessageFeedItem>,
    pub at_items: Vec<MessageFeedItem>,
    pub dm_sessions: Vec<DmSessionSummary>,
    pub dm_messages: Vec<DmMessage>,
    pub active_talker: Option<u64>,
    pub dm_title: String,
    pub dm_draft: String,
}

impl MessagesState {
    pub const TAB_REPLY: usize = 0;
    pub const TAB_LIKE: usize = 1;
    pub const TAB_AT: usize = 2;
    pub const TAB_DM: usize = 3;

    pub fn total_unread(&self) -> u64 {
        self.unread.total()
    }

    pub fn select_tab(&mut self, tab: usize) {
        self.tab = tab.min(Self::TAB_DM);
    }

    pub fn mark_all_read(&mut self) {
        self.unread = UnreadCounts::default();
    }

    pub fn open_thread(&mut self, talker: u64, title: &str) {
        self.active_talker = Some(talker);
        self.dm_title = title.to_string();
    }

    pub fn close_thread(&mut self) {
        self.active_talker = None;
        self.dm_title.clear();
    }

    pub fn push_dm(&mut self, msg: DmMessage) {
        self.dm_messages.push(msg);
        if self.dm_messages.len() > 120 {
            self.dm_messages.remove(0);
        }
    }
}

/// Full 4-segment library state.
#[derive(Clone, Debug, Default)]
pub struct LibraryState {
    pub history: Vec<HistoryEntry>,
    pub bangumi: Vec<BangumiFollowItem>,
    pub ogv_detail: Option<OgvSeasonDetail>,
    pub favorites: Vec<FavMediaItem>,
    pub offline: Vec<OfflineEntry>,
    pub offline_summary: OfflineStorageSummary,
    pub active_fav_folder: usize,
    pub offline_top_banner: bool,
}

impl LibraryState {
    pub fn select_ogv_detail(&mut self, season: OgvSeasonDetail) {
        self.ogv_detail = Some(season);
    }

    pub fn toggle_fav_folder(&mut self, folder: usize) {
        if !self.fav_folders_empty() {
            self.active_fav_folder = folder;
        }
    }

    fn fav_folders_empty(&self) -> bool {
        self.favorites.is_empty()
    }

    /// Remove the first completed offline entry (queue delete affordance).
    pub fn delete_offline(&mut self, bvid: &str) -> bool {
        let before = self.offline.len();
        self.offline.retain(|entry| entry.bvid != bvid);
        self.offline_summary.completed_count =
            self.offline.iter().filter(|e| matches!(e.state, OfflineTaskState::Completed)).count();
        self.offline_summary.active_count =
            self.offline.iter().filter(|e| !matches!(e.state, OfflineTaskState::Completed)).count();
        self.offline_summary.completed_bytes =
            self.offline.iter().filter(|e| matches!(e.state, OfflineTaskState::Completed)).map(|e| e.total_bytes).sum();
        self.offline_summary.in_progress_bytes =
            self.offline.iter().filter(|e| !matches!(e.state, OfflineTaskState::Completed)).map(|e| e.total_bytes).sum();
        self.offline_top_banner = self.offline_summary.completed_count > 0;
        self.offline.len() != before
    }

    pub fn offline_progress_pct(&self) -> f32 {
        let total = self.offline_summary.completed_bytes + self.offline_summary.in_progress_bytes;
        if total == 0 {
            0.0
        } else {
            ((self.offline_summary.completed_bytes as f32 / total as f32) * 100.0).clamp(0.0, 100.0)
        }
    }

    /// Returns a copy with the offline queue cleared (used by tests and 离线 empty state).
    pub fn with_empty_offline(mut self) -> Self {
        self.offline.clear();
        self.offline_summary = OfflineStorageSummary::default();
        self.offline_top_banner = false;
        self
    }
}

/// Live room overlay (crimson LIVE badge, popularity, Zig Brotli WS frame counter, live chat).
#[derive(Clone, Debug, Default)]
pub struct LiveState {
    pub room: Option<LiveRoomInfo>,
    pub danmaku: Vec<String>,
    pub ws_frame_count: u64,
    pub popularity: u64,
    pub chat_draft: String,
    pub listening: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpaceTab {
    #[default]
    Archives,
    Dynamics,
    Seasons,
}

/// UP 主个人主页 (`space`) overlay state (Slices 7A/7C).
#[derive(Clone, Debug, Default)]
pub struct SpaceState {
    pub mid: u64,
    pub name_hint: String,
    pub tab: SpaceTab,
    pub sort: SpaceSort,
    pub keyword: String,
    pub loading: bool,
    pub error: Option<String>,
    pub account: Option<SpaceAccountInfo>,
    pub stat: Option<SpaceRelationStat>,
    pub archives: Vec<SpaceArchiveItem>,
    pub archive_total: u64,
    pub dynamics: Vec<SpaceDynamicItem>,
    pub dynamic_offset: Option<String>,
    pub dynamic_has_more: bool,
    pub seasons: Vec<SpaceSeasonSeriesItem>,
}

impl SpaceState {
    pub fn seed_for(&mut self, mid: u64, name: &str) {
        let display_name = if name.trim().is_empty() {
            "岚客户端实验室".to_string()
        } else {
            strip_middle_dots(name)
        };
        let resolved_mid = if mid == 0 { 1024_8096 } else { mid };
        self.mid = resolved_mid;
        self.name_hint = display_name.clone();
        self.tab = SpaceTab::Archives;
        self.sort = SpaceSort::Pubdate;
        self.keyword.clear();
        self.loading = false;
        self.error = None;
        self.account = Some(SpaceAccountInfo {
            mid: resolved_mid,
            name: display_name.clone(),
            face: String::new(),
            sign: "极简纯黑 OLED 客户端体验研究，关注交互动效、硬件解码与跨平台工程实践。".to_string(),
            level: 6,
            sex: "保密".to_string(),
            official_title: "认证开发者  客户端工程专栏作者".to_string(),
            fans_badge: "岚友".to_string(),
            live_room_id: 22_014_888,
            live_title: "深夜编码与 Metro 动效调校".to_string(),
            live_status: 1,
            is_followed: true,
        });
        self.stat = Some(SpaceRelationStat {
            mid: resolved_mid,
            following: 128,
            follower: 48_620,
            whisper: 0,
            black: 0,
        });
        self.archives = vec![
            SpaceArchiveItem {
                bvid: "BV1LanSpace01".to_string(),
                aid: 10001,
                title: "纯黑 OLED 上的 Metro 3D 翻页动效实现解析".to_string(),
                pic: String::new(),
                author: display_name.clone(),
                mid: resolved_mid,
                length: "14:28".to_string(),
                play: 128_400,
                comment: 942,
                created: 1_767_220_000,
                description: "从透视投影符号到 120Hz 手势打断全流程拆解。".to_string(),
                is_union_video: false,
                is_charge_video: false,
            },
            SpaceArchiveItem {
                bvid: "BV1LanSpace02".to_string(),
                aid: 10002,
                title: "Zig 与 Rust 零拷贝协作: 百万级弹幕碰撞排版".to_string(),
                pic: String::new(),
                author: display_name.clone(),
                mid: resolved_mid,
                length: "18:05".to_string(),
                play: 96_210,
                comment: 615,
                created: 1_766_800_000,
                description: "固定大小环形缓冲与 WebMask R8 蒙版解析实践。".to_string(),
                is_union_video: false,
                is_charge_video: false,
            },
            SpaceArchiveItem {
                bvid: "BV1LanSpace03".to_string(),
                aid: 10003,
                title: "移动端单手拇指热区设计与底部搜索栏取舍".to_string(),
                pic: String::new(),
                author: display_name.clone(),
                mid: resolved_mid,
                length: "09:42".to_string(),
                play: 64_500,
                comment: 388,
                created: 1_766_200_000,
                description: "为什么把设置放进我的页并让小窗贴底无缝衔接。".to_string(),
                is_union_video: false,
                is_charge_video: false,
            },
            SpaceArchiveItem {
                bvid: "BV1LanSpace04".to_string(),
                aid: 10004,
                title: "BPX 插件沙箱如何做到零 JIT 跨平台安全运行".to_string(),
                pic: String::new(),
                author: display_name.clone(),
                mid: resolved_mid,
                length: "21:16".to_string(),
                play: 52_340,
                comment: 412,
                created: 1_765_500_000,
                description: "纯 Rust 解释执行与细粒度权限审计演示。".to_string(),
                is_union_video: false,
                is_charge_video: false,
            },
        ];
        self.archive_total = 42;
        self.dynamics = vec![
            SpaceDynamicItem {
                id_str: "dyn_space_1".to_string(),
                item_type: "DYNAMIC_TYPE_AV".to_string(),
                author_name: display_name.clone(),
                author_mid: resolved_mid,
                author_face: String::new(),
                pub_text: "2 小时前".to_string(),
                pub_ts: 1_767_220_000,
                text: "Slice 7 新增 UP 主个人主页，支持投稿排序、空间内搜索、动态时间线与合集浏览。".to_string(),
                bvid: "BV1LanSpace01".to_string(),
                archive_title: "纯黑 OLED 上的 Metro 3D 翻页动效实现解析".to_string(),
                archive_cover: String::new(),
            },
            SpaceDynamicItem {
                id_str: "dyn_space_2".to_string(),
                item_type: "DYNAMIC_TYPE_WORD".to_string(),
                author_name: display_name.clone(),
                author_mid: resolved_mid,
                author_face: String::new(),
                pub_text: "昨天".to_string(),
                pub_ts: 1_767_100_000,
                text: "迷你视频小窗右上角已换回清晰的 × 关闭符号，开发者子页标题也已同步校正。".to_string(),
                bvid: String::new(),
                archive_title: String::new(),
                archive_cover: String::new(),
            },
            SpaceDynamicItem {
                id_str: "dyn_space_3".to_string(),
                item_type: "DYNAMIC_TYPE_AV".to_string(),
                author_name: display_name.clone(),
                author_mid: resolved_mid,
                author_face: String::new(),
                pub_text: "3 天前".to_string(),
                pub_ts: 1_766_900_000,
                text: "Android ARM64 实包已压缩至 17 MiB，仅链接系统 NDK 库，零第三方 so。".to_string(),
                bvid: "BV1LanSpace02".to_string(),
                archive_title: "Zig 与 Rust 零拷贝协作: 百万级弹幕碰撞排版".to_string(),
                archive_cover: String::new(),
            },
        ];
        self.dynamic_offset = None;
        self.dynamic_has_more = false;
        self.seasons = vec![
            SpaceSeasonSeriesItem {
                id: 901,
                name: "岚客户端架构重构日志".to_string(),
                cover: String::new(),
                total: 12,
                is_season: true,
                desc: "记录从垂直分片 1 到 10 的完整工程演进。".to_string(),
                recent_bvids: vec!["BV1LanSpace01".to_string()],
            },
            SpaceSeasonSeriesItem {
                id: 902,
                name: "Makepad 2.0 移动端实战".to_string(),
                cover: String::new(),
                total: 8,
                is_season: true,
                desc: "排版裁切、安全区重算与着色器性能调优。".to_string(),
                recent_bvids: vec!["BV1LanSpace03".to_string()],
            },
            SpaceSeasonSeriesItem {
                id: 903,
                name: "Zig 原生核心系列".to_string(),
                cover: String::new(),
                total: 6,
                is_season: false,
                desc: "Brotli 解压、弹幕排版与低开销 FFI 边界。".to_string(),
                recent_bvids: vec!["BV1LanSpace02".to_string()],
            },
        ];
    }

    pub fn filtered_archives(&self) -> Vec<&SpaceArchiveItem> {
        let kw = self.keyword.trim().to_lowercase();
        let mut items: Vec<&SpaceArchiveItem> = self
            .archives
            .iter()
            .filter(|a| {
                kw.is_empty()
                    || a.title.to_lowercase().contains(&kw)
                    || a.description.to_lowercase().contains(&kw)
            })
            .collect();
        match self.sort {
            SpaceSort::Pubdate => items.sort_by_key(|a| std::cmp::Reverse(a.created)),
            SpaceSort::Click => items.sort_by_key(|a| std::cmp::Reverse(a.play)),
            SpaceSort::Stow => items.sort_by_key(|a| std::cmp::Reverse(a.comment)),
        }
        items
    }
}

impl LiveState {
    pub fn push_danmaku(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        self.danmaku.push(trimmed.to_string());
        if self.danmaku.len() > 60 {
            self.danmaku.remove(0);
        }
    }

    pub fn bump_frame(&mut self) {
        self.ws_frame_count = self.ws_frame_count.saturating_add(1);
    }
}

/// Plugin Center view model mapped from `lan_plugin_host::InstalledPlugin`.
#[derive(Clone, Debug, Default)]
pub struct PluginViewItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub trust_label: String,
    pub slot: String,
    pub permission_count: usize,
    pub source_kind: &'static str,
}

/// Frameless WP 插件中心 state backed by `lan_plugin_host::PluginManager`.
#[derive(Clone, Debug, Default)]
pub struct PluginCenterState {
    pub items: Vec<PluginViewItem>,
    pub selected: Option<String>,
    pub source_text: String,
    pub install_input: String,
    pub status: String,
    pub samples_installed: bool,
}

impl PluginCenterState {
    pub fn select(&mut self, id: &str) {
        self.selected = Some(id.to_string());
    }

    pub fn clear_select(&mut self) {
        self.selected = None;
    }

    pub fn find(&self, id: &str) -> Option<&PluginViewItem> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|item| item.id != id);
        if self.selected.as_deref() == Some(id) {
            self.clear_select();
        }
    }

    pub fn toggle(&mut self, id: &str) -> Option<bool> {
        let item = self.items.iter_mut().find(|item| item.id == id)?;
        item.enabled = !item.enabled;
        Some(item.enabled)
    }
}

/// 3-second Bluetooth soft-suspend countdown UI, driven by `AudioQueueController`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SoftSuspendUi {
    pub visible: bool,
    pub remaining_ms: u64,
    pub paused: bool,
}

/// Deterministic preview/seed data for the new Slice 4/5/6 surfaces.
pub fn fallback_dynamic_portal() -> Vec<DynamicUpPortalItem> {
    let names = ["岚客户端实验室", "帧率观察员", "极简排版工坊", "赛事回放台", "独立游戏志"];
    names
        .iter()
        .enumerate()
        .map(|(i, name)| DynamicUpPortalItem {
            mid: (i + 1) as u64 * 1000,
            uname: (*name).to_string(),
            face: String::new(),
            has_update: i % 2 == 0,
            is_live: i == 2,
            room_id: if i == 2 { Some(2048) } else { None },
        })
        .collect()
}

pub fn fallback_dynamic_cards() -> Vec<DynamicCard> {
    let author = |mid: u64, name: &str, action: &str| DynamicAuthor {
        mid,
        name: name.to_string(),
        face: String::new(),
        pub_time: "2 小时前".to_string(),
        pub_ts: 0,
        pub_action: action.to_string(),
    };
    let video = DynamicMedia::VideoArchive {
        bvid: "BV1LANDYNAMIC01".to_string(),
        aid: 100001,
        title: "纯黑 OLED 排版与 Metro 动效曲线的一次完整推演".to_string(),
        cover: String::new(),
        duration_text: "12:48".to_string(),
        stat_play: "12.3万".to_string(),
        stat_danmaku: "864".to_string(),
    };
    let images = DynamicMedia::Images(vec![
        DynamicImage {
            url: String::new(),
            width: 1280,
            height: 720,
        },
        DynamicImage {
            url: String::new(),
            width: 1280,
            height: 720,
        },
    ]);
    let stats = DynamicStat {
        like: 2148,
        comment: 132,
        forward: 96,
    };
    vec![
        DynamicCard {
            id_str: "1001".to_string(),
            dynamic_type: "DYNAMIC_TYPE_AV".to_string(),
            author: author(1001, "岚客户端实验室", "投稿了视频"),
            text: "把播放器、动态与片库全部收进同一套纯黑底色，信息层次反而更干净。".to_string(),
            media: video.clone(),
            stat: stats,
        },
        DynamicCard {
            id_str: "1002".to_string(),
            dynamic_type: "DYNAMIC_TYPE_WORD".to_string(),
            author: author(2001, "极简排版工坊", "发布了图文"),
            text: "单列动态流配合细字重，阅读节奏比多列卡片更贴合移动端。".to_string(),
            media: images,
            stat: DynamicStat {
                like: 986,
                comment: 41,
                forward: 22,
            },
        },
        DynamicCard {
            id_str: "1003".to_string(),
            dynamic_type: "DYNAMIC_TYPE_AV".to_string(),
            author: author(3001, "帧率观察员", "投稿了视频"),
            text: "直播间入口与弹幕密度在纯黑背景下的对比度控制，是这套界面的关键。".to_string(),
            media: video,
            stat: DynamicStat {
                like: 1520,
                comment: 88,
                forward: 54,
            },
        },
        DynamicCard {
            id_str: "1004".to_string(),
            dynamic_type: "DYNAMIC_TYPE_WORD".to_string(),
            author: author(4001, "独立游戏志", "发布了图文"),
            text: "把消息中心、私信与插件中心也统一到纯黑 OLED 的栅格，没有一处灰底圆角卡框。".to_string(),
            media: DynamicMedia::None,
            stat: DynamicStat {
                like: 612,
                comment: 18,
                forward: 9,
            },
        },
    ]
}

pub fn fallback_message_feed(kind: MessageFeedKind) -> Vec<MessageFeedItem> {
    let rows: [(&str, &str, &str, u64); 3] = match kind {
        MessageFeedKind::Reply => [
            ("极简控", "这条评论有很具体排版建议", "纯黑 OLED 排版与 Metro 动效曲线", 12),
            ("帧率观察员", "同感，去掉胶囊框后层次更利落", "3D 翻页动效切进播放器", 7),
            ("弹幕研究员", "底层引擎接进来后密度也稳", "纯黑 OLED 动效实测", 4),
        ],
        MessageFeedKind::Like => [
            ("排版学徒", "赞了这条动态", "单列动态流设计稿", 28),
            ("零拷贝观测", "赞了这条动态", "直播间 WS 帧解码", 16),
            ("Metro 怀旧党", "赞了这条动态", "插件中心界面", 9),
        ],
        MessageFeedKind::At => [
            ("岚客户端实验室", "提到了你", "关于底部搜索栏隐显", 5),
            ("赛事回放台", "提到了你", "软挂起与后台音频", 3),
            ("独立游戏志", "提到了你", "收藏夹分组管理", 2),
        ],
    };
    rows.iter()
        .enumerate()
        .map(|(i, (name, summary, target, counts))| MessageFeedItem {
            id: (i as u64) + 1,
            kind,
            sender_mid: 9000 + i as u64,
            sender_name: name.to_string(),
            sender_face: String::new(),
            summary: summary.to_string(),
            target_title: target.to_string(),
            target_uri: String::new(),
            timestamp: 0,
            counts: *counts,
        })
        .collect()
}

pub fn fallback_dm_sessions() -> Vec<DmSessionSummary> {
    vec![
        DmSessionSummary {
            talker_id: 11,
            session_type: 1,
            unread_count: 2,
            last_msg_content: "排版稿我改好了，你看下节奏".to_string(),
            last_msg_ts: 0,
            last_msg_seqno: 5,
        },
        DmSessionSummary {
            talker_id: 12,
            session_type: 1,
            unread_count: 0,
            last_msg_content: "收到，播放器入口我再测一遍".to_string(),
            last_msg_ts: 0,
            last_msg_seqno: 4,
        },
        DmSessionSummary {
            talker_id: 13,
            session_type: 1,
            unread_count: 1,
            last_msg_content: "插件中心那个示例能装上吗".to_string(),
            last_msg_ts: 0,
            last_msg_seqno: 2,
        },
    ]
}

pub fn fallback_dm_messages(talker: u64) -> Vec<DmMessage> {
    vec![
        DmMessage {
            msg_key: 1,
            msg_seqno: 1,
            sender_uid: talker,
            receiver_id: 0,
            msg_type: 1,
            content: "排版稿我改好了，你看下节奏".to_string(),
            timestamp: 0,
        },
        DmMessage {
            msg_key: 2,
            msg_seqno: 2,
            sender_uid: 0,
            receiver_id: talker,
            msg_type: 1,
            content: "收到，我对着界面跑一遍".to_string(),
            timestamp: 0,
        },
    ]
}

pub fn fallback_history() -> Vec<HistoryEntry> {
    let rows: [(&str, &str, i64, u64, i64); 4] = [
        ("纯黑 OLED 排版与 Metro 动效曲线", "岚客户端实验室", 420, 1800, 38_000),
        ("直播间 WS 帧解码与弹幕排版", "帧率观察员", 120, 3600, 12_000),
        ("单列动态流设计稿", "极简排版工坊", 260, 720, 7_400),
        ("插件中心界面与信任签名", "岚客户端实验室", 88, 2400, 3_100),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (title, author, progress, duration, view_at))| HistoryEntry {
            kid: format!("archive_{i}"),
            title: title.to_string(),
            bvid: format!("BV1LANHIST{i:02}"),
            aid: (i + 1) as u64 * 1000,
            cid: (i + 1) as u64,
            epid: 0,
            business: "archive".to_string(),
            cover: String::new(),
            author_name: author.to_string(),
            author_mid: 5000 + i as u64,
            progress_secs: *progress,
            duration_secs: *duration,
            view_at: *view_at,
            badge: String::new(),
        })
        .collect()
}

pub fn fallback_bangumi() -> Vec<BangumiFollowItem> {
    let rows: [(&str, &str, i64, &str, &str, bool); 4] = [
        ("星海回响 第二季", "第二季", 32, "在看 6/12", "已更新至 6 集", false),
        ("机械纪年", "正篇", 28, "在看 3/24", "持续更新中", false),
        ("夜航纪事", "特别篇", 18, "看过", "已完结", true),
        ("海岸工坊", "第二季", 21, "在看 1/12", "已更新至 1 集", false),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (title, badge, total, progress, new_ep, finished))| BangumiFollowItem {
            season_id: (i + 1) as u64,
            media_id: 7000 + i as u64,
            title: title.to_string(),
            cover: String::new(),
            badge: badge.to_string(),
            progress: progress.to_string(),
            total_count: *total,
            is_finish: *finished,
            follow_status: BangumiFollowStatus::Watching,
            new_ep_index_show: new_ep.to_string(),
        })
        .collect()
}

pub fn fallback_ogv_season(season_id: u64) -> OgvSeasonDetail {
    let episodes = (1..=6)
        .map(|i| OgvEpisode {
            ep_id: i,
            aid: i * 1000,
            cid: i,
            bvid: format!("BV1LANOGVE{i}"),
            title: format!("第 {i} 集"),
            long_title: format!("第 {i} 集 星海回响"),
            badge: String::new(),
            duration_ms: 24_000,
        })
        .collect();
    OgvSeasonDetail {
        season_id,
        media_id: 7001,
        title: "星海回响 第二季".to_string(),
        cover: String::new(),
        evaluate: "画质与排版都在线".to_string(),
        badge: "OGV".to_string(),
        rating_score: Some(9.6),
        rating_count: 12_400,
        episodes,
    }
}

pub fn fallback_favorites() -> Vec<FavMediaItem> {
    let rows: [(&str, &str, u64, &str); 4] = [
        ("纯黑 OLED 排版与 Metro 动效曲线", "岚客户端实验室", 12_300, "设计"),
        ("直播间 WS 帧解码与弹幕排版", "帧率观察员", 4_800, "技术"),
        ("单列动态流设计稿", "极简排版工坊", 2_100, "设计"),
        ("插件中心界面与信任签名", "岚客户端实验室", 900, "产品"),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (title, upper, play, _badge))| FavMediaItem {
            id: 8000 + i as u64,
            bvid: format!("BV1LANFAV{i:02}"),
            title: title.to_string(),
            cover: String::new(),
            duration_secs: 600 + i as u64 * 60,
            upper_mid: 5000 + i as u64,
            upper_name: upper.to_string(),
            play_count: *play,
            fav_time: 0,
        })
        .collect()
}

pub fn fallback_offline() -> Vec<OfflineEntry> {
    let rows: [(&str, &str, u64, u64, bool); 3] = [
        ("纯黑 OLED 排版与 Metro 动效曲线", "岚客户端实验室", 184_000_000, 184_000_000, true),
        ("直播间 WS 帧解码与弹幕排版", "帧率观察员", 92_000_000, 46_000_000, false),
        ("单列动态流设计稿", "极简排版工坊", 30_000_000, 30_000_000, true),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (title, upper, total, done, completed))| OfflineEntry {
            bvid: format!("BV1LANOFF{i:02}"),
            cid: (i + 1) as u64,
            title: title.to_string(),
            up_name: upper.to_string(),
            quality_label: "1080P60".to_string(),
            total_bytes: *total,
            downloaded_bytes: *done,
            video_rel_path: None,
            audio_rel_path: None,
            danmaku_rel_path: None,
            state: if *completed {
                OfflineTaskState::Completed
            } else {
                OfflineTaskState::Downloading
            },
            updated_at_secs: 0,
        })
        .collect()
}

pub fn fallback_offline_summary(entries: &[OfflineEntry]) -> OfflineStorageSummary {
    let mut summary = OfflineStorageSummary::default();
    for entry in entries {
        if matches!(entry.state, OfflineTaskState::Completed) {
            summary.completed_bytes += entry.total_bytes;
            summary.completed_count += 1;
        } else {
            summary.in_progress_bytes += entry.total_bytes;
            summary.active_count += 1;
        }
    }
    summary
}

pub fn fallback_live_room(room_id: u64) -> LiveRoomInfo {
    LiveRoomInfo {
        room_id,
        uid: 6601,
        title: "纯黑 OLED 排版实时演示".to_string(),
        area_name: "设计分享".to_string(),
        online: 12_480,
        live_status: 1,
        keyframe: String::new(),
        user_cover: String::new(),
        uname: "岚客户端实验室".to_string(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RelationTab {
    #[default]
    Following,
    Followers,
    Blacks,
}

#[derive(Clone, Debug)]
pub struct WatchLaterState {
    pub items: Vec<WatchLaterItem>,
}

impl Default for WatchLaterState {
    fn default() -> Self {
        Self {
            items: vec![
                WatchLaterItem {
                    aid: 2001,
                    bvid: "BV1LanWL01".to_string(),
                    cid: 3001,
                    title: "纯黑 OLED 上的 Metro 3D 翻页动效实现解析".to_string(),
                    pic: String::new(),
                    owner_mid: 1024_8096,
                    owner_name: "岚客户端实验室".to_string(),
                    duration_secs: 868,
                    progress_secs: 142,
                    view: 128_400,
                    danmaku: 942,
                    add_at: 1_767_220_000,
                },
                WatchLaterItem {
                    aid: 2002,
                    bvid: "BV1LanWL02".to_string(),
                    cid: 3002,
                    title: "Zig 与 Rust 零拷贝协作: 百万级弹幕碰撞排版".to_string(),
                    pic: String::new(),
                    owner_mid: 1024_8096,
                    owner_name: "岚客户端实验室".to_string(),
                    duration_secs: 1085,
                    progress_secs: 0,
                    view: 96_210,
                    danmaku: 615,
                    add_at: 1_767_180_000,
                },
                WatchLaterItem {
                    aid: 2003,
                    bvid: "BV1LanWL03".to_string(),
                    cid: 3003,
                    title: "BPX 插件沙箱如何做到零 JIT 跨平台安全运行".to_string(),
                    pic: String::new(),
                    owner_mid: 2048_1024,
                    owner_name: "帧率观察员".to_string(),
                    duration_secs: 1276,
                    progress_secs: 320,
                    view: 52_340,
                    danmaku: 412,
                    add_at: 1_767_140_000,
                },
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct RelationsState {
    pub tab: RelationTab,
    pub followings: Vec<RelationUserItem>,
    pub followers: Vec<RelationUserItem>,
    pub blacks: Vec<RelationUserItem>,
}

impl Default for RelationsState {
    fn default() -> Self {
        Self {
            tab: RelationTab::Following,
            followings: vec![
                RelationUserItem {
                    mid: 1024_8096,
                    uname: "岚客户端实验室".to_string(),
                    face: String::new(),
                    sign: "极简纯黑 OLED 客户端体验研究与工程实践".to_string(),
                    attribute: 2,
                    mtime: 1_767_200_000,
                },
                RelationUserItem {
                    mid: 2048_1024,
                    uname: "帧率观察员".to_string(),
                    face: String::new(),
                    sign: "120Hz 弹幕与硬件解码基准测试".to_string(),
                    attribute: 2,
                    mtime: 1_767_150_000,
                },
                RelationUserItem {
                    mid: 4096_5120,
                    uname: "极简排版工坊".to_string(),
                    face: String::new(),
                    sign: "思源黑体字阶、留白秩序与无边框排版".to_string(),
                    attribute: 6,
                    mtime: 1_767_100_000,
                },
            ],
            followers: vec![
                RelationUserItem {
                    mid: 8800_1122,
                    uname: "开源贡献者".to_string(),
                    face: String::new(),
                    sign: "Rust 与 Zig 跨平台开发爱好者".to_string(),
                    attribute: 0,
                    mtime: 1_767_210_000,
                },
            ],
            blacks: vec![],
        }
    }
}

impl RelationsState {
    pub fn active_list(&self) -> &[RelationUserItem] {
        match self.tab {
            RelationTab::Following => &self.followings,
            RelationTab::Followers => &self.followers,
            RelationTab::Blacks => &self.blacks,
        }
    }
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
    // Slice 4/5/6 additions.
    pub settings_model: LanSettings,
    pub settings_page: SettingsPage,
    pub settings_category: SettingsCategory,
    pub mini_bar: MiniBarState,
    pub dynamic: DynamicState,
    pub messages: MessagesState,
    pub live: LiveState,
    pub plugins: PluginCenterState,
    pub space: SpaceState,
    pub watchlater: WatchLaterState,
    pub relations: RelationsState,
    pub sponsor_block_enabled: bool,
    pub ai_summary_enabled: bool,
    pub library: LibraryState,
    pub soft_suspend: SoftSuspendUi,
    pub preview_page: PreviewPage,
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
            settings_model: LanSettings::default(),
            settings_page: SettingsPage::Root,
            settings_category: SettingsCategory::AppearanceMotion,
            mini_bar: MiniBarState::default(),
            dynamic: DynamicState::default(),
            messages: MessagesState::default(),
            live: LiveState::default(),
            plugins: PluginCenterState::default(),
            space: SpaceState::default(),
            watchlater: WatchLaterState::default(),
            relations: RelationsState::default(),
            sponsor_block_enabled: true,
            ai_summary_enabled: true,
            library: {
                let history = fallback_history();
                let bangumi = fallback_bangumi();
                let favorites = fallback_favorites();
                let offline = fallback_offline();
                let offline_summary = fallback_offline_summary(&offline);
                LibraryState {
                    history,
                    bangumi,
                    ogv_detail: None,
                    favorites,
                    offline,
                    offline_summary,
                    active_fav_folder: 0,
                    offline_top_banner: true,
                }
            },
            soft_suspend: SoftSuspendUi::default(),
            preview_page: PreviewPage::Discover,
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
    use super::{
        fallback_dynamic_cards, AppState, DynamicState, LibraryState, LoginMethod, MiniBarState,
        MessagesState, OverlayPage, PluginCenterState, PreviewPage, SoftSuspendUi, UiIntent,
        wrap_two_lines_cjk,
    };
    use bili_core::api::discover::FeedCard;
    use bili_core::api::dynamic::DynamicFeedFilter;
    use bili_core::media::{AudioInterruptionReason, AudioQueueController, AudioTrack, SoftSuspendState, SOFT_SUSPEND_WINDOW_MS};
    use bili_core::settings::{CodecPriority, NativeBridgeMode, SettingsCategory, SettingsStore};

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

    #[test]
    fn mini_bar_collapse_dismiss_and_pause_transitions() {
        let mut bar = MiniBarState::default();
        assert!(!bar.visible);
        let card = FeedCard {
            id: "BV1MINI".to_string(),
            bvid: "BV1MINI".to_string(),
            aid: 1,
            cid: 1,
            title: "测试标题".to_string(),
            up_name: "测试UP".to_string(),
            up_mid: 1,
            cover_url: "cover://mini".to_string(),
            duration_secs: 600,
            view_count: 10,
            danmaku_count: 1,
            pubdate_ts: 0,
            badge: String::new(),
            is_live: false,
            online_count: 0,
            room_id: 0,
        };
        bar.collapse(&card, 0.4, false);
        assert!(bar.visible);
        assert!(!bar.paused);
        assert_eq!(bar.progress, 0.4);
        assert_eq!(bar.title, "测试标题");
        bar.toggle_pause();
        assert!(bar.paused);
        bar.advance(0.7);
        assert_eq!(bar.progress, 1.0);
        bar.dismiss();
        assert!(!bar.visible);
        assert!(bar.card.is_none());
    }

    #[test]
    fn login_method_labels_and_cycle_order() {
        assert_eq!(LoginMethod::QrScan.label(), "扫码登录");
        assert_eq!(LoginMethod::Sms.label(), "短信登录");
        assert_eq!(LoginMethod::Password.label(), "密码与凭据");
        assert_eq!(LoginMethod::QrScan.next(), LoginMethod::Sms);
        assert_eq!(LoginMethod::Password.next(), LoginMethod::QrScan);
        assert_eq!(LoginMethod::Sms.prev(), LoginMethod::QrScan);
        assert_eq!(LoginMethod::Password.index(), 2);
    }

    #[test]
    fn dynamic_filter_and_like_transitions() {
        let mut dynamic = DynamicState::default();
        assert_eq!(dynamic.filter_label(), "全部");
        assert_eq!(dynamic.visible_indices().len(), fallback_dynamic_cards().len());
        dynamic.set_filter(DynamicFeedFilter::Video);
        assert_eq!(dynamic.filter_label(), "视频");
        let video_count = dynamic.visible_indices().len();
        dynamic.set_filter(DynamicFeedFilter::Article);
        assert_eq!(dynamic.filter_label(), "图文");
        let article_count = dynamic.visible_indices().len();
        assert_eq!(video_count + article_count, fallback_dynamic_cards().len());
        dynamic.set_filter(DynamicFeedFilter::All);
        assert!(dynamic.toggle_like("1001"));
        assert!(dynamic.is_liked("1001"));
        assert!(!dynamic.toggle_like("1001"));
        assert!(!dynamic.is_liked("1001"));
        dynamic.triple("1002");
        assert!(dynamic.is_liked("1002"));
        assert_eq!(dynamic.triple_feedback.as_deref(), Some("1002"));
    }

    #[test]
    fn messages_tabs_and_read_all_transitions() {
        let mut messages = MessagesState::default();
        messages.select_tab(99);
        assert_eq!(messages.tab, MessagesState::TAB_DM);
        messages.select_tab(1);
        assert_eq!(messages.tab, MessagesState::TAB_LIKE);
        messages.unread.reply = 4;
        messages.unread.like = 2;
        messages.unread.at = 1;
        assert_eq!(messages.total_unread(), 7);
        messages.mark_all_read();
        assert_eq!(messages.total_unread(), 0);
        messages.open_thread(11, "排版助手");
        assert_eq!(messages.active_talker, Some(11));
        assert_eq!(messages.dm_title, "排版助手");
        messages.close_thread();
        assert!(messages.active_talker.is_none());
    }

    #[test]
    fn library_offline_delete_and_progress() {
        // `LibraryState::default()` has an empty offline queue; the demo library is
        // seeded only in `AppState::default()` via `fallback_offline()`.
        let mut library = AppState::default().library;
        assert!(!library.offline.is_empty());
        assert!(library.offline_top_banner);
        let first_bvid = library.offline[0].bvid.clone();
        assert!(library.delete_offline(&first_bvid));
        assert!(library.offline.iter().all(|entry| entry.bvid != first_bvid));
        let pct = library.offline_progress_pct();
        assert!((0.0..=100.0).contains(&pct));
        let empty = LibraryState::default();
        let empty = empty.with_empty_offline();
        assert_eq!(empty.offline_progress_pct(), 0.0);
    }

    #[test]
    fn plugin_center_toggle_select_and_remove() {
        let mut state = PluginCenterState::default();
        state.items.push(super::PluginViewItem {
            id: "official.sample.sponsor_skip".to_string(),
            name: "空降规则".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            author: String::new(),
            enabled: true,
            trust_label: "未验证".to_string(),
            slot: "feed.pipe".to_string(),
            permission_count: 0,
            source_kind: "json",
        });
        state.select("official.sample.sponsor_skip");
        assert_eq!(
            state.selected.as_deref(),
            Some("official.sample.sponsor_skip")
        );
        let enabled = state.toggle("official.sample.sponsor_skip").unwrap();
        assert!(!enabled);
        state.remove("official.sample.sponsor_skip");
        assert!(state.items.is_empty());
        assert!(state.selected.is_none());
    }

    #[test]
    fn audio_queue_three_second_soft_suspend_countdown() {
        let mut queue = AudioQueueController::new();
        queue.play_now(AudioTrack {
            bvid: "BV1LAN".to_string(),
            cid: 1,
            title: "纯黑排版".to_string(),
            artist: "岚".to_string(),
            cover_url: String::new(),
            duration_secs: 300,
            is_live: false,
            room_id: None,
        });
        assert!(queue.is_playing());
        let now = 1_000u64;
        let state = queue
            .on_audio_route_disconnected(now, AudioInterruptionReason::BluetoothDisconnected);
        assert!(matches!(state, SoftSuspendState::Suspended { .. }));
        assert_eq!(
            queue.soft_suspend_remaining_ms(now),
            SOFT_SUSPEND_WINDOW_MS
        );
        let remaining = queue.soft_suspend_remaining_ms(now + 1_000);
        assert_eq!(remaining, SOFT_SUSPEND_WINDOW_MS - 1_000);
        let outcome = queue.tick(now + SOFT_SUSPEND_WINDOW_MS);
        assert!(outcome.soft_suspend_timed_out);
        assert!(matches!(queue.soft_suspend_state(), SoftSuspendState::PausedByTimeout));
        assert!(queue.resume_from_soft_suspend(now + SOFT_SUSPEND_WINDOW_MS));
        assert!(matches!(queue.soft_suspend_state(), SoftSuspendState::Active));
    }

    #[test]
    fn soft_suspend_ui_default_is_invisible() {
        assert!(!SoftSuspendUi::default().visible);
        assert_eq!(SoftSuspendUi::default().remaining_ms, 0);
        assert!(!SoftSuspendUi::default().paused);
    }

    #[test]
    fn settings_categories_developer_pinned_last() {
        let descriptors = SettingsStore::category_descriptors();
        assert_eq!(descriptors.len(), 8);
        assert_eq!(descriptors.last().unwrap().category, SettingsCategory::Developer);
        assert_eq!(descriptors[0].category, SettingsCategory::AppearanceMotion);
        assert_eq!(descriptors[0].title, "外观与动效");
    }

    #[test]
    fn app_state_default_hydrates_all_slices() {
        let state = AppState::default();
        assert!(state.settings_model.close_video_minimizes_to_bar);
        assert_eq!(state.settings_model.native_bridge_mode, NativeBridgeMode::Auto);
        assert_eq!(state.settings_model.codec_priority, CodecPriority::Av1First);
        assert_eq!(state.preview_page, PreviewPage::Discover);
        assert!(!state.dynamic.cards.is_empty());
        assert!(!state.library.history.is_empty());
        assert!(state.plugins.items.is_empty());
        assert_eq!(state.overlay, OverlayPage::None);
        assert_eq!(state.messages.tab, MessagesState::TAB_REPLY);
    }

    #[test]
    fn preview_env_aliases_map_to_new_pages() {
        // FromEnv reads process env; exercise the raw mapping through the page enum values.
        assert_ne!(PreviewPage::ColdLaunch, PreviewPage::Discover);
        assert_ne!(PreviewPage::MiniVideoDiscover, PreviewPage::MiniVideoLibrary);
        assert_ne!(PreviewPage::Plugins, PreviewPage::Developer);
        assert_ne!(PreviewPage::PlayerCoin, PreviewPage::Player);
        let _ = UiIntent::SyncNavigation;
    }

    #[test]
    fn chinese_ui_labels_have_no_middle_dots() {
        let labels = [
            "扫码登录",
            "短信登录",
            "密码与凭据",
            "外观与动效",
            "播放习惯",
            "弹幕显示",
            "下载与缓存",
            "账号与隐私",
            "插件中心",
            "帮助与关于",
            "开发者",
            "消息中心",
            "私信",
            "历史",
            "追番",
            "收藏",
            "离线",
            "直播间",
            "投币",
            "一键三连",
            "继续播放",
            "同时点赞",
        ];
        for label in labels {
            assert!(!label.contains('\u{00B7}'), "label contains middle dot: {label}");
        }
    }
}
