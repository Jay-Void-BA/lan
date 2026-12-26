// Metro UI v3 App orchestration: OLED pure black, WP Pivot + Story swipe + parallax,
// 180ms sub-channel directional slide, 3D Turnstile Settings & Player, Zig dual engine,
// live Search/Player/Auth bridge integration, preview hooks, and double-back exit guard.
// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, Instant};

use bili_core::api::discover::{
    format_count_cn, format_duration, rgba_to_bgra_u32, DiscoverChannel, FeedCard,
};
use bili_core::api::player::CommentSortMode;
use bili_core::auth::QrPollState;
use bili_core::config::AppBrandConfig;
use lan_zig_ffi::{DanmakuEngine, DanmakuInput, DanmakuViewport, MediaRingBuffer};
use makepad_widgets::image_cache::ImageCacheImpl;
use makepad_widgets::makepad_platform::event::TouchState;
use makepad_widgets::*;

use crate::bridge::{CoreBridge, CoreCommand, CoreEvent};
use crate::state::{
    compute_cover_height, compute_player_stage_height, fallback_comments, fallback_hot_words,
    fallback_preview_card, parse_preview_window_size, strip_middle_dots, truncate_display_width,
    CachedCoverTextures, DanmakuOverlayLine, LibrarySegment, OverlayPage, PlayerTab,
    PreviewConfig, PreviewPage, RootPivot, UiIntent, QUALITY_OPTIONS, SPEED_OPTIONS,
};
use crate::theme::palette;
use crate::turnstile::TurnstileView;
use crate::widgets::set_wp_toggle_visual;
use crate::App;

const EXIT_GUARD_WINDOW: Duration = Duration::from_secs(2);
const TOAST_DURATION: Duration = Duration::from_secs(2);
const PIVOT_PARALLAX_FACTOR: f64 = 0.42;
const PIVOT_TAB_STRIDE: f64 = 98.0;
const EDGE_EXCLUSION_PX: f64 = 20.0;
const DANMAKU_LINE_HEIGHT: f32 = 24.0;
const DANMAKU_TOP_MARGIN: f32 = 46.0;
const DANMAKU_BOTTOM_MARGIN: f32 = 46.0;

const DRAG_AXIS_NONE: u8 = 0;
const DRAG_AXIS_HORIZ: u8 = 1;
const DRAG_AXIS_VERT: u8 = 2;

const DEFAULT_DANMAKU_TEXTS: [&str; 5] = [
    "这排版真干净",
    "纯黑 OLED 质感拉满",
    "Source Han Sans 细字重太舒服了",
    "3D 翻页动效很利落",
    "Zig 弹幕引擎就绪",
];

fn decode_texture(cx: &mut Cx, rgba: &[u8], width: u32, height: u32) -> Option<Texture> {
    if width == 0 || height == 0 || rgba.is_empty() {
        return None;
    }
    let bgra = rgba_to_bgra_u32(rgba);
    Some(Texture::new_with_format(
        cx,
        TextureFormat::VecBGRAu8_32 {
            width: width as usize,
            height: height as usize,
            data: Some(bgra),
            updated: TextureUpdated::Full,
        },
    ))
}

fn hex_rgb_to_vec4(rgb: u32, alpha: f32) -> Vec4f {
    Vec4f {
        x: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        y: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        z: (rgb & 0xFF) as f32 / 255.0,
        w: alpha.clamp(0.0, 1.0),
    }
}

impl App {
    pub fn startup(&mut self, cx: &mut Cx) {
        self.run_zig_dual_smoke_check();
        self.populate_brand_about(cx);

        let bridge = CoreBridge::spawn();
        self.bridge = Some(bridge);

        let preview = PreviewConfig::from_env();
        let (win_w, win_h) = parse_preview_window_size();
        if (win_w - 390.0).abs() > 0.5 || (win_h - 844.0).abs() > 0.5 {
            let mut win = self.ui.widget(cx, ids!(main_window));
            script_apply_eval!(cx, win, {
                use mod.pod.vec2
                window +: { inner_size: vec2(#(win_w), #(win_h)) }
            });
            cx.push_unique_platform_op(CxOsOp::ResizeWindow(
                CxWindowPool::id_zero(),
                dvec2(win_w, win_h),
            ));
        }
        self.state.viewport_width = win_w;
        self.state.viewport_height = win_h;
        self.state.card_cover_height = compute_cover_height(win_w);
        self.state.player_stage_height = compute_player_stage_height(win_w);
        self.story_slide_offset = -win_w;
        self.story_slide_target = -win_w;

        self.state.active_channel = preview.channel;
        self.state.simulate_safe_area = preview.simulate_safe_area;
        if preview.simulate_safe_area {
            self.state.safe_top = 28.0;
            self.state.safe_bottom = 24.0;
        }
        self.state.preview_locked =
            preview.turnstile_deg.is_some() || preview.page != PreviewPage::Discover;

        // Kick off Discover channel load immediately on startup.
        self.request_channel(self.state.active_channel, 1, false);
        self.seed_search_hot_words(cx);
        self.apply_safe_areas(cx);
        self.apply_player_stage_height(cx);
        self.sync_subchannel_bar(cx);
        self.sync_library_segments(cx);
        self.sync_settings_ui(cx);
        self.sync_profile_ui(cx);
        self.sync_story_ui(cx);

        // Apply deterministic preview hooks or launch cold-launch stagger.
        match preview.page {
            PreviewPage::Settings => {
                self.state.active_pivot = RootPivot::Discover;
                self.state.overlay = OverlayPage::Settings;
                self.sync_navigation(cx);
                self.set_turnstile_state(
                    cx,
                    ids!(settings_turnstile),
                    preview.turnstile_deg,
                    true,
                );
            }
            PreviewPage::Player => {
                self.state.active_pivot = RootPivot::Discover;
                self.state.overlay = OverlayPage::Player;
                self.state.player.preview_pending_first_card = true;
                let fallback = fallback_preview_card();
                self.populate_player_from_card(cx, &fallback, false);
                self.state.player.comments = fallback_comments();
                self.step_zig_danmaku(cx);
                self.sync_player_ui(cx);
                self.sync_navigation(cx);
                self.set_turnstile_state(cx, ids!(player_turnstile), preview.turnstile_deg, true);
            }
            PreviewPage::Search => {
                self.state.active_pivot = RootPivot::Discover;
                self.state.overlay = OverlayPage::Search;
                self.request_trending_if_needed();
                self.sync_navigation(cx);
            }
            PreviewPage::Story => {
                self.state.active_pivot = RootPivot::Story;
                self.state.overlay = OverlayPage::None;
                self.story_slide_offset = 0.0;
                self.story_slide_target = 0.0;
                self.pivot_parallax_offset = Self::pivot_anchor_offset(RootPivot::Story);
                self.pivot_parallax_target = self.pivot_parallax_offset;
                self.apply_pivot_parallax(cx);
                self.ui.view(cx, ids!(story_layer)).set_visible(cx, true);
                self.sync_navigation(cx);
                self.sync_story_ui(cx);
                self.sync_story_layer_position(cx);
            }
            PreviewPage::Dynamic => {
                self.state.active_pivot = RootPivot::Dynamic;
                self.state.overlay = OverlayPage::None;
                self.pivot_parallax_offset = Self::pivot_anchor_offset(RootPivot::Dynamic);
                self.pivot_parallax_target = self.pivot_parallax_offset;
                self.apply_pivot_parallax(cx);
                self.sync_navigation(cx);
            }
            PreviewPage::Library => {
                self.state.active_pivot = RootPivot::Library;
                self.state.overlay = OverlayPage::None;
                self.pivot_parallax_offset = Self::pivot_anchor_offset(RootPivot::Library);
                self.pivot_parallax_target = self.pivot_parallax_offset;
                self.apply_pivot_parallax(cx);
                self.sync_navigation(cx);
            }
            PreviewPage::Profile => {
                self.state.active_pivot = RootPivot::Profile;
                self.state.overlay = OverlayPage::None;
                self.pivot_parallax_offset = Self::pivot_anchor_offset(RootPivot::Profile);
                self.pivot_parallax_target = self.pivot_parallax_offset;
                self.apply_pivot_parallax(cx);
                self.sync_navigation(cx);
            }
            PreviewPage::Discover => {
                self.state.active_pivot = RootPivot::Discover;
                if let Some(deg) = preview.turnstile_deg {
                    self.state.overlay = OverlayPage::Settings;
                    self.sync_navigation(cx);
                    self.set_turnstile_state(cx, ids!(settings_turnstile), Some(deg), true);
                } else {
                    self.state.overlay = OverlayPage::None;
                    self.sync_navigation(cx);
                    self.ui
                        .widget(cx, ids!(settings_turnstile))
                        .set_visible(cx, false);
                    self.ui
                        .widget(cx, ids!(player_turnstile))
                        .set_visible(cx, false);
                    if !preview.simulate_safe_area {
                        if let Some(mut ts) = self
                            .ui
                            .widget(cx, ids!(root_launch_turnstile))
                            .borrow_mut::<TurnstileView>()
                        {
                            ts.trigger_cold_launch(cx);
                        }
                    }
                }
            }
        }

        self.ui.redraw(cx);
    }

    fn set_turnstile_state(
        &mut self,
        cx: &mut Cx,
        id: &[LiveId],
        locked_deg: Option<f32>,
        settled: bool,
    ) {
        if let Some(mut ts) = self.ui.widget(cx, id).borrow_mut::<TurnstileView>() {
            ts.set_reduce_motion(!self.state.settings.turnstile_3d);
            if let Some(deg) = locked_deg {
                ts.lock_preview_angle(cx, deg);
            } else if settled {
                ts.show_settled(cx);
            }
        }
    }

    /// Instantiates BOTH MediaRingBuffer AND DanmakuEngine on startup.
    fn run_zig_dual_smoke_check(&mut self) {
        let ring_res = (|| -> Result<usize, String> {
            let mut ring = MediaRingBuffer::new(64 * 1024, 0)
                .map_err(|e| format!("环形缓冲初始化失败: {e:?}"))?;
            let payload = b"lan-zig-v3-ok";
            let written = ring
                .write(0, payload)
                .map_err(|e| format!("写入失败: {e:?}"))?;
            let mut out = [0u8; 32];
            let read = ring
                .read_at(0, &mut out[..written])
                .map_err(|e| format!("读取失败: {e:?}"))?;
            if &out[..read] != payload {
                return Err("校验不一致".to_string());
            }
            Ok(64)
        })();

        let dm_res = (|| -> Result<DanmakuEngine, String> {
            let mut engine =
                DanmakuEngine::new().map_err(|e| format!("弹幕引擎初始化失败: {e:?}"))?;
            engine
                .configure(DanmakuViewport {
                    width: self.state.viewport_width as f32,
                    height: self.state.player_stage_height as f32,
                    line_height: DANMAKU_LINE_HEIGHT,
                    top_margin: DANMAKU_TOP_MARGIN,
                    area_ratio: 0.56,
                    density_limit: 48,
                    speed_scale: 1.0,
                })
                .map_err(|e| format!("弹幕视口配置失败: {e:?}"))?;
            let items: Vec<DanmakuInput> = DEFAULT_DANMAKU_TEXTS
                .iter()
                .enumerate()
                .map(|(i, text)| DanmakuInput {
                    id: (i + 1) as u64,
                    start_ms: (i as u32) * 3_500,
                    duration_ms: 9_000,
                    mode: 1,
                    weight: 6,
                    color_rgb: if i == 2 { 0x38BDF8 } else { 0xFFFFFF },
                    font_px: 13.5,
                    measured_width: (text.chars().count() as f32 * 14.0).max(60.0),
                })
                .collect();
            engine
                .load(&items)
                .map_err(|e| format!("弹幕加载失败: {e:?}"))?;
            let _ = engine.step(5_000);
            Ok(engine)
        })();

        self.state.zig_ring_ok = ring_res.is_ok();
        match dm_res {
            Ok(engine) => {
                self.state.zig_danmaku_ok = true;
                self.danmaku_engine = Some(engine);
            }
            Err(_) => {
                self.state.zig_danmaku_ok = false;
            }
        }

        if let (Ok(kb), true) = (ring_res, self.state.zig_danmaku_ok) {
            self.state.zig_status_text = format!("zig-core 静态库  弹幕与 {kb} KiB 环形缓冲就绪");
        } else {
            self.state.zig_status_text = format!(
                "环形缓冲 {}  弹幕引擎 {}",
                if self.state.zig_ring_ok {
                    "就绪"
                } else {
                    "异常"
                },
                if self.state.zig_danmaku_ok {
                    "就绪"
                } else {
                    "异常"
                }
            );
        }
    }

    fn populate_brand_about(&mut self, cx: &mut Cx) {
        let brand = AppBrandConfig::current();
        self.ui
            .label(cx, ids!(about_name_value))
            .set_text(cx, brand.display_name);
        self.ui
            .label(cx, ids!(about_version_value))
            .set_text(cx, brand.version);
        self.ui
            .label(cx, ids!(about_id_value))
            .set_text(cx, brand.package_id);
        self.ui
            .label(cx, ids!(about_repo_value))
            .set_text(cx, brand.repo_url);
        let note = format!("{} 开源  协议参考 {}", brand.license, brand.upstream_ref);
        self.ui
            .label(cx, ids!(about_license_note))
            .set_text(cx, &note);
        self.ui
            .label(cx, ids!(profile_zig_status))
            .set_text(cx, &self.state.zig_status_text);
    }

    pub fn handle_signals(&mut self, cx: &mut Cx) {
        let events: Vec<CoreEvent> = match &self.bridge {
            Some(bridge) => bridge.event_rx.try_iter().collect(),
            None => return,
        };
        if events.is_empty() {
            return;
        }

        for ev in events {
            match ev {
                CoreEvent::ChannelLoaded {
                    channel,
                    page,
                    cards,
                    has_more,
                } => {
                    let feed = self.state.feed_mut(channel);
                    feed.loading = false;
                    feed.error = None;
                    feed.has_more = has_more;
                    feed.page = page;
                    if page <= 1 {
                        feed.cards = cards;
                    } else {
                        feed.cards.extend(cards);
                    }
                    // If previewing Story or Player before the first Discover feed arrived, hydrate it.
                    if channel == self.state.active_channel {
                        if let Some(first) = self.state.feed(channel).cards.first().cloned() {
                            if self.state.player.preview_pending_first_card
                                && self.state.overlay == OverlayPage::Player
                            {
                                self.state.player.preview_pending_first_card = false;
                                self.populate_player_from_card(cx, &first, true);
                                self.sync_player_ui(cx);
                            }
                            if self.state.active_pivot == RootPivot::Story {
                                self.sync_story_ui(cx);
                            }
                        }
                    }
                }
                CoreEvent::ChannelFailed { channel, message } => {
                    let feed = self.state.feed_mut(channel);
                    feed.loading = false;
                    feed.error = Some(message);
                }
                CoreEvent::CoverLoaded { url, image } => {
                    self.state.in_flight_covers.remove(&url);
                    if let Some(main_tex) =
                        decode_texture(cx, &image.rgba, image.width, image.height)
                    {
                        let blur_tex = if image.is_portrait {
                            decode_texture(
                                cx,
                                &image.blur_rgba,
                                image.blur_width,
                                image.blur_height,
                            )
                        } else {
                            None
                        };
                        self.state.insert_cover(
                            url.clone(),
                            CachedCoverTextures {
                                main: main_tex,
                                blur: blur_tex,
                                is_portrait: image.is_portrait,
                            },
                        );
                        if self.state.overlay == OverlayPage::Player
                            && self
                                .state
                                .player
                                .active_card
                                .as_ref()
                                .is_some_and(|c| c.cover_url == url)
                        {
                            self.sync_player_cover(cx);
                        }
                        if self.state.active_pivot == RootPivot::Story {
                            self.sync_story_ui(cx);
                        }
                    } else {
                        self.state.failed_covers.insert(url);
                    }
                }
                CoreEvent::CoverFailed { url } => {
                    self.state.in_flight_covers.remove(&url);
                    self.state.failed_covers.insert(url);
                }
                CoreEvent::TrendingLoaded { words } => {
                    self.state.search.hot_loading = false;
                    if !words.is_empty() {
                        self.state.search.hot_words = words;
                        self.sync_hot_words_ui(cx);
                    }
                }
                CoreEvent::TrendingFailed => {
                    self.state.search.hot_loading = false;
                }
                CoreEvent::SearchResultsLoaded { keyword, cards } => {
                    if keyword == self.state.search.searched_keyword {
                        self.state.search.searching = false;
                        self.state.search.error = None;
                        self.state.search.results = cards;
                        self.sync_search_ui(cx);
                    }
                }
                CoreEvent::SearchFailed { keyword, message } => {
                    if keyword == self.state.search.searched_keyword {
                        self.state.search.searching = false;
                        self.state.search.error = Some(message);
                        self.sync_search_ui(cx);
                    }
                }
                CoreEvent::VideoDetailLoaded { detail } => {
                    let is_current = self
                        .state
                        .player
                        .active_card
                        .as_ref()
                        .is_some_and(|c| c.bvid == detail.bvid || c.bvid.is_empty());
                    if is_current {
                        let aid = detail.aid;
                        self.state.player.duration_ms =
                            (detail.duration_secs.saturating_mul(1000)).max(30_000) as u32;
                        self.state.player.detail = Some(detail);
                        self.state.player.detail_loading = false;
                        self.state.player.error = None;
                        if aid > 0 {
                            self.request_comments(aid, self.state.player.comment_sort);
                        }
                        self.sync_player_ui(cx);
                    }
                }
                CoreEvent::VideoDetailFailed { message } => {
                    self.state.player.detail_loading = false;
                    self.state.player.error = Some(message);
                    self.sync_player_ui(cx);
                }
                CoreEvent::CommentsLoaded { aid, sort, items } => {
                    let cur_aid = self
                        .state
                        .player
                        .detail
                        .as_ref()
                        .map(|d| d.aid)
                        .or_else(|| self.state.player.active_card.as_ref().map(|c| c.aid))
                        .unwrap_or(0);
                    if aid == cur_aid && sort == self.state.player.comment_sort {
                        self.state.player.comments_loading = false;
                        if !items.is_empty() {
                            self.state.player.comments = items;
                        }
                        self.sync_player_ui(cx);
                    }
                }
                CoreEvent::CommentsFailed { aid: _ } => {
                    self.state.player.comments_loading = false;
                }
                CoreEvent::QrChallengeReady { challenge } => {
                    self.state.auth.busy = false;
                    self.state.auth.error = None;
                    self.state.auth.qr_status_text =
                        "凭据已生成，请在客户端扫码后点击检查状态".to_string();
                    self.state.auth.qr_challenge = Some(challenge);
                    self.sync_login_ui(cx);
                }
                CoreEvent::QrPollUpdated { state } => {
                    self.state.auth.busy = false;
                    match state {
                        QrPollState::Waiting => {
                            self.state.auth.qr_status_text = "等待扫码确认".to_string();
                        }
                        QrPollState::ScannedUnconfirmed => {
                            self.state.auth.qr_status_text = "已扫码，请在手机端确认".to_string();
                        }
                        QrPollState::Expired => {
                            self.state.auth.qr_status_text = "二维码已过期，请重新获取".to_string();
                            self.state.auth.qr_challenge = None;
                        }
                        QrPollState::Confirmed(session) => {
                            self.state.auth.logged_in_name = Some(session.uname);
                            self.state.auth.logged_in_mid = Some(session.mid);
                            self.state.auth.qr_challenge = None;
                            self.state.auth.error = None;
                            self.state.auth.qr_status_text = "登录成功".to_string();
                            self.close_overlay(cx);
                            self.sync_profile_ui(cx);
                            self.show_toast(cx, "账号已登录");
                        }
                    }
                    self.sync_login_ui(cx);
                }
                CoreEvent::AuthSessionConfirmed { session } => {
                    self.state.auth.busy = false;
                    self.state.auth.logged_in_name = Some(session.uname);
                    self.state.auth.logged_in_mid = Some(session.mid);
                    self.state.auth.error = None;
                    self.close_overlay(cx);
                    self.sync_profile_ui(cx);
                    self.show_toast(cx, "凭据导入成功");
                }
                CoreEvent::AuthFailed { message } => {
                    self.state.auth.busy = false;
                    self.state.auth.error = Some(message);
                    self.sync_login_ui(cx);
                }
                CoreEvent::LoggedOut => {
                    self.state.auth.logged_in_name = None;
                    self.state.auth.logged_in_mid = None;
                    self.sync_profile_ui(cx);
                    self.show_toast(cx, "已退出登录");
                }
            }
        }

        self.ui.redraw(cx);
    }

    pub fn handle_geom_change(&mut self, cx: &mut Cx, ev: &WindowGeomChangeEvent) {
        let width = ev.new_geom.inner_size.x;
        let height = ev.new_geom.inner_size.y;
        if width > 100.0 {
            self.state.viewport_width = width;
            self.state.card_cover_height = compute_cover_height(width);
            self.state.player_stage_height = compute_player_stage_height(width);
            self.apply_player_stage_height(cx);
            if let Some(engine) = &mut self.danmaku_engine {
                let _ = engine.configure(DanmakuViewport {
                    width: width as f32,
                    height: self.state.player_stage_height as f32,
                    line_height: DANMAKU_LINE_HEIGHT,
                    top_margin: DANMAKU_TOP_MARGIN,
                    area_ratio: 0.56,
                    density_limit: 48,
                    speed_scale: 1.0,
                });
            }
            if self.state.active_pivot != RootPivot::Story {
                self.story_slide_offset = -width;
                self.story_slide_target = -width;
            }
        }
        if height > 100.0 {
            self.state.viewport_height = height;
        }
        let insets = ev.new_geom.safe_area_insets;
        let sim_top = if self.state.simulate_safe_area {
            28.0
        } else {
            0.0
        };
        let sim_bottom = if self.state.simulate_safe_area {
            24.0
        } else {
            0.0
        };
        self.state.safe_top = insets.top.max(sim_top);
        self.state.safe_bottom = insets.bottom.max(sim_bottom);
        self.apply_safe_areas(cx);
        self.ui.redraw(cx);
    }

    pub fn handle_anim_frame(&mut self, cx: &mut Cx, event: &Event) {
        let now_instant = Instant::now();
        let mut need_next = false;

        // Auto-expire toast & double-back exit guard.
        if let Some(until) = self.state.toast_until {
            if now_instant >= until {
                self.state.toast_until = None;
                self.state.toast_message = None;
                self.ui.view(cx, ids!(toast_layer)).set_visible(cx, false);
            } else {
                need_next = true;
            }
        }
        if let Some(until) = self.state.exit_toast_until {
            if now_instant >= until {
                self.state.exit_toast_until = None;
                self.ui
                    .view(cx, ids!(exit_toast_layer))
                    .set_visible(cx, false);
            } else {
                let rem = (until - now_instant).as_secs_f64() / EXIT_GUARD_WINDOW.as_secs_f64();
                let bar_w = ((self.state.viewport_width - 32.0) * rem.clamp(0.0, 1.0)).max(2.0);
                let mut fill = self.ui.view(cx, ids!(exit_toast_fill));
                script_apply_eval!(cx, fill, { width: #(bar_w) });
                need_next = true;
            }
        }

        if let Some(ne) = self.anim_next_frame.is_event(event) {
            let dt = match self.last_anim_time {
                Some(prev) => (ne.time - prev).clamp(0.0, 0.05),
                None => 1.0 / 60.0,
            };
            self.last_anim_time = Some(ne.time);

            // Damped Pivot header parallax bounce settle.
            let p_diff = self.pivot_parallax_target - self.pivot_parallax_offset;
            if p_diff.abs() > 0.25 {
                let k = 1.0 - (-dt * 16.0).exp();
                self.pivot_parallax_offset += p_diff * k;
                self.apply_pivot_parallax(cx);
                need_next = true;
            } else if self.pivot_parallax_offset != self.pivot_parallax_target {
                self.pivot_parallax_offset = self.pivot_parallax_target;
                self.apply_pivot_parallax(cx);
            }

            // Story slide settle (-width <-> 0).
            let s_diff = self.story_slide_target - self.story_slide_offset;
            if s_diff.abs() > 0.5 {
                let k = 1.0 - (-dt * 15.0).exp();
                self.story_slide_offset += s_diff * k;
                self.sync_story_layer_position(cx);
                need_next = true;
            } else if self.story_slide_offset != self.story_slide_target {
                self.story_slide_offset = self.story_slide_target;
                self.sync_story_layer_position(cx);
                if self.state.active_pivot != RootPivot::Story {
                    self.ui.view(cx, ids!(story_layer)).set_visible(cx, false);
                }
            }

            // Sub-channel directional slide (180ms settle).
            if self.channel_slide_offset.abs() > 0.3 {
                let k = 1.0 - (-dt * 20.0).exp();
                self.channel_slide_offset *= 1.0 - k;
                if self.channel_slide_offset.abs() <= 0.3 {
                    self.channel_slide_offset = 0.0;
                } else {
                    need_next = true;
                }
                self.apply_channel_slide(cx);
            }

            // Live danmaku clock tick when Player is open & playing.
            if self.state.overlay == OverlayPage::Player && self.state.player.playing {
                let should_tick = self
                    .last_player_tick
                    .is_none_or(|prev| ne.time - prev >= 0.08);
                if should_tick {
                    let step_ms = self
                        .last_player_tick
                        .map_or(80u32, |prev| ((ne.time - prev) * 1000.0).clamp(0.0, 250.0) as u32);
                    self.last_player_tick = Some(ne.time);
                    let speed = SPEED_OPTIONS[self.state.player.speed_idx];
                    let delta = (step_ms as f32 * speed) as u32;
                    let dur = self.state.player.duration_ms.max(1_000);
                    self.state.player.playhead_ms = (self.state.player.playhead_ms + delta) % dur;
                    self.step_zig_danmaku(cx);
                    self.sync_player_progress_ui(cx);
                }
                need_next = true;
            } else {
                self.last_player_tick = None;
            }

            if need_next {
                self.anim_next_frame = cx.new_next_frame();
            } else {
                self.last_anim_time = None;
            }
            self.ui.redraw(cx);
        }
    }

    /// Global horizontal swipe across `[Story (-1)] <-> [Discover (0)] <-> [Dynamic (1)] <-> [Library (2)] <-> [Profile (3)]`.
    /// Enforces `|dx| > 1.5 * |dy|` angle lock, `20dp` edge exclusion, `0.42x` header parallax, and damped non-looping bounce.
    pub fn handle_shell_swipe(&mut self, cx: &mut Cx, event: &Event) {
        if self.state.overlay != OverlayPage::None {
            self.shell_drag_start = None;
            self.shell_drag_axis = DRAG_AXIS_NONE;
            return;
        }

        let interrupt_launch = matches!(
            event,
            Event::TouchUpdate(te) if te.touches.first().is_some_and(|t| matches!(t.state, TouchState::Start))
        ) || matches!(event, Event::MouseDown(_));
        if interrupt_launch {
            if let Some(mut ts) = self
                .ui
                .widget(cx, ids!(root_launch_turnstile))
                .borrow_mut::<TurnstileView>()
            {
                if ts.is_animating() {
                    ts.interrupt_launch(cx);
                }
            }
        }

        let w = self.state.viewport_width.max(240.0);
        match event {
            Event::TouchUpdate(te) => {
                if let Some(touch) = te.touches.first() {
                    match touch.state {
                        TouchState::Start => self.begin_shell_drag(touch.abs, w),
                        TouchState::Move => self.update_shell_drag(cx, touch.abs, w),
                        TouchState::Stop => self.end_shell_drag(cx, w),
                        _ => {}
                    }
                }
            }
            Event::MouseDown(me) => self.begin_shell_drag(me.abs, w),
            Event::MouseMove(me) => self.update_shell_drag(cx, me.abs, w),
            Event::MouseUp(_) => self.end_shell_drag(cx, w),
            _ => {}
        }
    }

    fn begin_shell_drag(&mut self, pos: Vec2d, width: f64) {
        // 20dp left/right edge exclusion so OS system back gestures never conflict.
        if pos.x < EDGE_EXCLUSION_PX || pos.x > width - EDGE_EXCLUSION_PX {
            self.shell_drag_start = None;
            self.shell_drag_axis = DRAG_AXIS_NONE;
            return;
        }
        self.shell_drag_start = Some(pos);
        self.shell_drag_axis = DRAG_AXIS_NONE;
        self.shell_drag_dx = 0.0;
    }

    fn update_shell_drag(&mut self, cx: &mut Cx, pos: Vec2d, width: f64) {
        let Some(start) = self.shell_drag_start else {
            return;
        };
        let dx = pos.x - start.x;
        let dy = pos.y - start.y;
        if self.shell_drag_axis == DRAG_AXIS_NONE && (dx.abs() > 14.0 || dy.abs() > 14.0) {
            self.shell_drag_axis = if dx.abs() > dy.abs() * 1.5 {
                DRAG_AXIS_HORIZ
            } else {
                DRAG_AXIS_VERT
            };
        }
        if self.shell_drag_axis != DRAG_AXIS_HORIZ {
            return;
        }
        self.shell_drag_dx = dx;

        let cur = self.state.active_pivot;
        let base = Self::pivot_anchor_offset(cur);
        if cur == RootPivot::Discover && dx > 0.0 {
            // Glide Negative-1 Story in smoothly from the left.
            self.ui.view(cx, ids!(story_layer)).set_visible(cx, true);
            self.story_slide_offset = (-width + dx).clamp(-width, 0.0);
            self.story_slide_target = self.story_slide_offset;
            self.sync_story_layer_position(cx);
            self.pivot_parallax_offset = base + dx * PIVOT_PARALLAX_FACTOR * 0.5;
            self.apply_pivot_parallax(cx);
        } else if cur == RootPivot::Story && dx < 0.0 {
            // Glide Story back out to the left toward Discover.
            self.story_slide_offset = dx.clamp(-width, 0.0);
            self.story_slide_target = self.story_slide_offset;
            self.sync_story_layer_position(cx);
        } else {
            let at_far_left = cur == RootPivot::Story && dx > 0.0;
            let at_far_right = cur == RootPivot::Profile && dx < 0.0;
            let offset = if at_far_left || at_far_right {
                base + dx.signum() * (dx.abs().powf(0.68) * 2.2).min(28.0)
            } else {
                base + (dx * PIVOT_PARALLAX_FACTOR).clamp(-64.0, 64.0)
            };
            self.pivot_parallax_offset = offset;
            self.pivot_parallax_target = offset;
            self.apply_pivot_parallax(cx);
        }
        self.ui.redraw(cx);
    }

    fn end_shell_drag(&mut self, cx: &mut Cx, width: f64) {
        if self.shell_drag_axis == DRAG_AXIS_HORIZ {
            let dx = self.shell_drag_dx;
            let idx = self.state.active_pivot.index();
            if dx <= -56.0 && idx < RootPivot::Profile.index() {
                self.switch_root_pivot(cx, RootPivot::from_index(idx + 1));
            } else if dx >= 56.0 && idx > RootPivot::Story.index() {
                self.switch_root_pivot(cx, RootPivot::from_index(idx - 1));
            } else {
                // Snap Story cleanly back to its resting state.
                self.story_slide_target = if self.state.active_pivot == RootPivot::Story {
                    0.0
                } else {
                    -width
                };
            }
            self.pivot_parallax_target = Self::pivot_anchor_offset(self.state.active_pivot);
            self.last_anim_time = None;
            self.anim_next_frame = cx.new_next_frame();
            self.ui.redraw(cx);
        }
        self.shell_drag_start = None;
        self.shell_drag_axis = DRAG_AXIS_NONE;
        self.shell_drag_dx = 0.0;
    }

    pub fn handle_widget_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.state.overlay == OverlayPage::Search {
            let input = self.ui.text_input(cx, ids!(search_input));
            if input.changed(actions).is_some() {
                self.state.search.query = input.text();
            }
            if input.returned(actions).is_some() {
                let query = input.text();
                self.submit_search(cx, &query);
            }
        }
        if self.state.overlay == OverlayPage::Login {
            let cookie_in = self.ui.text_input(cx, ids!(login_cookie_input));
            if cookie_in.returned(actions).is_some() {
                let raw = cookie_in.text();
                self.submit_cookie_import(cx, &raw);
            }
        }
    }

    pub fn handle_ui_hits(&mut self, cx: &mut Cx, event: &Event) {
        match self.state.overlay {
            OverlayPage::Settings => {
                if self.tapped(cx, event, ids!(settings_back_btn)) {
                    self.close_overlay(cx);
                } else if self.tapped(cx, event, ids!(row_toggle_turnstile)) {
                    self.state.settings.turnstile_3d = !self.state.settings.turnstile_3d;
                    let reduce = !self.state.settings.turnstile_3d;
                    for id in [ids!(settings_turnstile), ids!(player_turnstile)] {
                        if let Some(mut ts) = self.ui.widget(cx, id).borrow_mut::<TurnstileView>() {
                            ts.set_reduce_motion(reduce);
                        }
                    }
                    self.sync_settings_ui(cx);
                    self.ui.redraw(cx);
                } else if self.tapped(cx, event, ids!(row_toggle_search_hide)) {
                    self.state.settings.search_auto_hide = !self.state.settings.search_auto_hide;
                    if !self.state.settings.search_auto_hide {
                        self.state.search_dock_tucked = false;
                        self.sync_search_dock_visibility(cx);
                    }
                    self.sync_settings_ui(cx);
                    self.ui.redraw(cx);
                } else if self.tapped(cx, event, ids!(row_toggle_landscape)) {
                    self.state.settings.landscape_top_social =
                        !self.state.settings.landscape_top_social;
                    self.sync_settings_ui(cx);
                    self.ui.redraw(cx);
                } else if self.tapped(cx, event, ids!(row_toggle_double_back)) {
                    self.state.settings.double_back_exit = !self.state.settings.double_back_exit;
                    self.sync_settings_ui(cx);
                    self.ui.redraw(cx);
                }
                return;
            }
            OverlayPage::Player => {
                self.handle_player_hits(cx, event);
                return;
            }
            OverlayPage::Search => {
                self.handle_search_hits(cx, event);
                return;
            }
            OverlayPage::Login => {
                self.handle_login_hits(cx, event);
                return;
            }
            OverlayPage::None => {}
        }

        // Story layer hits.
        if self.state.active_pivot == RootPivot::Story {
            if self.tapped(cx, event, ids!(story_back_btn)) {
                self.switch_root_pivot(cx, RootPivot::Discover);
            } else if self.tapped(cx, event, ids!(story_act_like)) {
                self.state.story.liked = !self.state.story.liked;
                self.sync_story_ui(cx);
                self.ui.redraw(cx);
            } else if self.tapped(cx, event, ids!(story_act_fav)) {
                self.state.story.faved = !self.state.story.faved;
                self.sync_story_ui(cx);
                self.ui.redraw(cx);
            } else if self.tapped(cx, event, ids!(story_act_comment)) {
                if let Some(card) = self.current_story_card() {
                    self.open_player(cx, card);
                }
            } else if self.tapped(cx, event, ids!(story_act_share)) {
                self.show_toast(cx, "已复制视频分享链接");
            }
            return;
        }

        // Giant Top Main Pivot Header taps.
        if self.tapped(cx, event, ids!(pivot_discover)) {
            self.switch_root_pivot(cx, RootPivot::Discover);
            return;
        } else if self.tapped(cx, event, ids!(pivot_dynamic)) {
            self.switch_root_pivot(cx, RootPivot::Dynamic);
            return;
        } else if self.tapped(cx, event, ids!(pivot_library)) {
            self.switch_root_pivot(cx, RootPivot::Library);
            return;
        } else if self.tapped(cx, event, ids!(pivot_profile)) {
            self.switch_root_pivot(cx, RootPivot::Profile);
            return;
        }

        match self.state.active_pivot {
            RootPivot::Discover => {
                if self.tapped(cx, event, ids!(sub_recommend)) {
                    self.switch_channel(cx, DiscoverChannel::Recommend);
                } else if self.tapped(cx, event, ids!(sub_popular)) {
                    self.switch_channel(cx, DiscoverChannel::Popular);
                } else if self.tapped(cx, event, ids!(sub_partition)) {
                    self.switch_channel(cx, DiscoverChannel::Partition);
                } else if self.tapped(cx, event, ids!(sub_live)) {
                    self.switch_channel(cx, DiscoverChannel::Live);
                } else if self.tapped(cx, event, ids!(search_settings_btn)) {
                    self.open_settings(cx);
                } else if self.tapped(cx, event, ids!(search_trigger)) {
                    self.snap_search_hairline_accent(cx, true);
                    self.open_search(cx);
                }
            }
            RootPivot::Dynamic => {
                if self.tapped(cx, event, ids!(dynamic_login_btn)) {
                    self.open_login(cx);
                } else if self.tapped(cx, event, ids!(dynamic_back_discover_btn)) {
                    self.switch_root_pivot(cx, RootPivot::Discover);
                }
            }
            RootPivot::Library => {
                if self.tapped(cx, event, ids!(seg_history)) {
                    self.switch_library_segment(cx, LibrarySegment::History);
                } else if self.tapped(cx, event, ids!(seg_bangumi)) {
                    self.switch_library_segment(cx, LibrarySegment::Bangumi);
                } else if self.tapped(cx, event, ids!(seg_favorites)) {
                    self.switch_library_segment(cx, LibrarySegment::Favorites);
                } else if self.tapped(cx, event, ids!(seg_offline)) {
                    self.switch_library_segment(cx, LibrarySegment::Offline);
                } else if self.tapped(cx, event, ids!(library_login_btn)) {
                    self.open_login(cx);
                }
            }
            RootPivot::Profile => {
                if self.tapped(cx, event, ids!(profile_settings_row)) {
                    self.open_settings(cx);
                } else if self.tapped(cx, event, ids!(profile_login_btn)) {
                    self.open_login(cx);
                } else if self.tapped(cx, event, ids!(profile_logout_btn)) {
                    if let Some(bridge) = &self.bridge {
                        bridge.send(CoreCommand::Logout);
                    }
                } else if self.tapped(cx, event, ids!(profile_accounts_row)) {
                    self.show_toast(cx, "多账号路由已按主账号与独立取流隔离");
                } else if self.tapped(cx, event, ids!(profile_zig_row)) {
                    self.show_toast(cx, &self.state.zig_status_text.clone());
                }
            }
            RootPivot::Story => {}
        }
    }

    fn handle_player_hits(&mut self, cx: &mut Cx, event: &Event) {
        if self.tapped(cx, event, ids!(player_back_btn)) {
            self.close_overlay(cx);
        } else if self.tapped(cx, event, ids!(player_play_btn)) {
            self.state.player.playing = !self.state.player.playing;
            self.sync_player_progress_ui(cx);
            if self.state.player.playing {
                self.last_player_tick = None;
                self.anim_next_frame = cx.new_next_frame();
            }
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(player_audio_btn)) {
            self.state.player.audio_only = !self.state.player.audio_only;
            let color = if self.state.player.audio_only {
                palette::CYAN_SHEEN
            } else {
                palette::TEXT_PURE
            };
            let mut lbl = self.ui.label(cx, ids!(player_audio_label));
            script_apply_eval!(cx, lbl, { draw_text +: { color: #(color) } });
            self.show_toast(
                cx,
                if self.state.player.audio_only {
                    "已切换为听视频模式"
                } else {
                    "已恢复画面播放"
                },
            );
        } else if self.tapped(cx, event, ids!(player_more_btn)) {
            self.show_toast(cx, "更多播控面板将于下一阶段接入");
        } else if self.tapped(cx, event, ids!(player_speed_btn)) {
            self.state.player.speed_idx = (self.state.player.speed_idx + 1) % SPEED_OPTIONS.len();
            self.sync_player_progress_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(player_quality_btn)) {
            self.state.player.quality_idx =
                (self.state.player.quality_idx + 1) % QUALITY_OPTIONS.len();
            self.sync_player_progress_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(player_fs_btn)) {
            self.show_toast(cx, "横屏全屏由设备方向或播放后端接管");
        } else if self.tapped(cx, event, ids!(p_tab_intro)) {
            self.state.player.active_tab = PlayerTab::Intro;
            self.sync_player_tabs(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_tab_comments)) {
            self.state.player.active_tab = PlayerTab::Comments;
            self.sync_player_tabs(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_danmaku_toggle)) {
            self.state.player.danmaku_enabled = !self.state.player.danmaku_enabled;
            self.sync_player_tabs(cx);
            self.step_zig_danmaku(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_danmaku_send_btn)) {
            self.show_toast(cx, "弹幕发送需登录账号");
        } else if self.tapped(cx, event, ids!(p_follow_btn)) {
            self.state.player.followed = !self.state.player.followed;
            self.sync_player_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_act_like)) {
            self.state.player.liked = !self.state.player.liked;
            self.sync_player_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_act_coin)) {
            self.state.player.coined = !self.state.player.coined;
            self.sync_player_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_act_fav)) {
            self.state.player.faved = !self.state.player.faved;
            self.sync_player_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(p_act_share)) {
            self.show_toast(cx, "已复制视频链接");
        } else if self.tapped(cx, event, ids!(c_sort_hot)) {
            self.switch_comment_sort(cx, CommentSortMode::Hot);
        } else if self.tapped(cx, event, ids!(c_sort_time)) {
            self.switch_comment_sort(cx, CommentSortMode::Time);
        } else {
            for (i, id) in [
                ids!(p_part_0),
                ids!(p_part_1),
                ids!(p_part_2),
                ids!(p_part_3),
            ]
            .into_iter()
            .enumerate()
            {
                if self.tapped(cx, event, id) {
                    self.state.player.selected_part = i;
                    self.sync_player_parts(cx);
                    self.ui.redraw(cx);
                    return;
                }
            }
            for (i, id) in [ids!(p_related_0), ids!(p_related_1), ids!(p_related_2)]
                .into_iter()
                .enumerate()
            {
                if self.tapped(cx, event, id) {
                    if let Some(card) = self
                        .state
                        .player
                        .detail
                        .as_ref()
                        .and_then(|d| d.related.get(i))
                        .cloned()
                    {
                        self.populate_player_from_card(cx, &card, true);
                        self.sync_player_ui(cx);
                        self.ui.redraw(cx);
                    }
                    return;
                }
            }
        }
    }

    fn handle_search_hits(&mut self, cx: &mut Cx, event: &Event) {
        if self.tapped(cx, event, ids!(search_close_btn)) {
            self.close_overlay(cx);
        } else if self.tapped(cx, event, ids!(search_clear_btn)) {
            self.state.search.query.clear();
            self.state.search.results.clear();
            self.state.search.searched_keyword.clear();
            self.state.search.error = None;
            self.ui.text_input(cx, ids!(search_input)).set_text(cx, "");
            self.sync_search_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(search_submit_btn)) {
            let query = self.ui.text_input(cx, ids!(search_input)).text();
            self.submit_search(cx, &query);
        } else {
            let hot_ids = [
                ids!(hot_word_0),
                ids!(hot_word_1),
                ids!(hot_word_2),
                ids!(hot_word_3),
                ids!(hot_word_4),
                ids!(hot_word_5),
            ];
            for (idx, id) in hot_ids.into_iter().enumerate() {
                if self.tapped(cx, event, id) {
                    if let Some(word) = self.state.search.hot_words.get(idx).cloned() {
                        self.ui
                            .text_input(cx, ids!(search_input))
                            .set_text(cx, &word.keyword);
                        self.submit_search(cx, &word.keyword);
                    }
                    return;
                }
            }
        }
    }

    fn handle_login_hits(&mut self, cx: &mut Cx, event: &Event) {
        if self.tapped(cx, event, ids!(login_close_btn)) {
            self.close_overlay(cx);
        } else if self.tapped(cx, event, ids!(login_qr_btn)) {
            self.state.auth.busy = true;
            self.state.auth.error = None;
            self.state.auth.qr_status_text = "正在请求 Web 扫码凭据".to_string();
            if let Some(bridge) = &self.bridge {
                bridge.send(CoreCommand::RequestWebQr);
            }
            self.sync_login_ui(cx);
            self.ui.redraw(cx);
        } else if self.tapped(cx, event, ids!(login_qr_poll_btn)) {
            if let Some(ch) = self.state.auth.qr_challenge.clone() {
                self.state.auth.busy = true;
                if let Some(bridge) = &self.bridge {
                    bridge.send(CoreCommand::PollWebQr {
                        qrcode_key: ch.token,
                    });
                }
                self.sync_login_ui(cx);
                self.ui.redraw(cx);
            } else {
                self.state.auth.qr_status_text = "请先获取扫码凭据".to_string();
                self.sync_login_ui(cx);
                self.ui.redraw(cx);
            }
        } else if self.tapped(cx, event, ids!(login_cookie_submit)) {
            let raw = self.ui.text_input(cx, ids!(login_cookie_input)).text();
            self.submit_cookie_import(cx, &raw);
        }
    }

    pub fn drain_intents(&mut self, cx: &mut Cx) {
        if self.state.pending_intents.is_empty() {
            return;
        }
        let intents: Vec<UiIntent> = std::mem::take(&mut self.state.pending_intents);
        for intent in intents {
            match intent {
                UiIntent::RetryChannel(ch) => {
                    self.request_channel(ch, 1, true);
                    self.ui.redraw(cx);
                }
                UiIntent::LoadMore(ch) => {
                    let next_page = self.state.feed(ch).page.saturating_add(1).max(2);
                    if !self.state.feed(ch).loading && self.state.feed(ch).has_more {
                        self.request_channel(ch, next_page, false);
                    }
                }
                UiIntent::RequestCover(url) => {
                    if let Some(bridge) = &self.bridge {
                        bridge.send(CoreCommand::FetchCover { url });
                    }
                }
                UiIntent::OpenVideo(card) => {
                    self.open_player(cx, card);
                }
                UiIntent::FeedScrollDelta(dy) => {
                    if self.state.settings.search_auto_hide
                        && self.state.active_pivot == RootPivot::Discover
                    {
                        let next_tucked = if dy > 10.0 {
                            true
                        } else if dy < -8.0 {
                            false
                        } else {
                            self.state.search_dock_tucked
                        };
                        if next_tucked != self.state.search_dock_tucked {
                            self.state.search_dock_tucked = next_tucked;
                            self.sync_search_dock_visibility(cx);
                            self.ui.redraw(cx);
                        }
                    }
                }
                UiIntent::ToggleLikeComment(rpid) => {
                    if let Some(c) = self.state.player.comments.iter_mut().find(|c| c.rpid == rpid)
                    {
                        c.like_count = c.like_count.saturating_add(1);
                        self.ui.redraw(cx);
                    }
                }
            }
        }
    }

    pub fn on_back_pressed(&mut self, cx: &mut Cx) -> bool {
        // 1. Search / Login overlay
        if matches!(self.state.overlay, OverlayPage::Search | OverlayPage::Login) {
            self.close_overlay(cx);
            return true;
        }
        // 2. Player / Settings 3D Turnstile
        if matches!(
            self.state.overlay,
            OverlayPage::Player | OverlayPage::Settings
        ) {
            self.close_overlay(cx);
            return true;
        }
        // 3. Negative-1 Story
        if self.state.active_pivot == RootPivot::Story {
            self.switch_root_pivot(cx, RootPivot::Discover);
            return true;
        }
        // 4. Non-root Main Pivot -> Discover
        if self.state.active_pivot != RootPivot::Discover {
            self.switch_root_pivot(cx, RootPivot::Discover);
            return true;
        }
        // 5. Root Discover double-back exit guard (2.0s window)
        if !self.state.settings.double_back_exit {
            return false;
        }
        let now = Instant::now();
        if self.state.exit_toast_until.is_some_and(|until| now < until) {
            self.state.exit_toast_until = None;
            return false;
        }
        self.state.exit_toast_until = Some(now + EXIT_GUARD_WINDOW);
        self.ui
            .view(cx, ids!(exit_toast_layer))
            .set_visible(cx, true);
        self.anim_next_frame = cx.new_next_frame();
        self.ui.redraw(cx);
        true
    }

    fn request_channel(&mut self, channel: DiscoverChannel, page: u32, force_refresh: bool) {
        let feed = self.state.feed_mut(channel);
        if feed.loading && !force_refresh {
            return;
        }
        feed.loading = true;
        feed.requested_once = true;
        if page <= 1 {
            feed.error = None;
        }
        if let Some(bridge) = &self.bridge {
            bridge.send(CoreCommand::LoadChannel { channel, page });
        }
    }

    fn request_trending_if_needed(&mut self) {
        if self.state.search.hot_requested {
            return;
        }
        self.state.search.hot_requested = true;
        self.state.search.hot_loading = true;
        if let Some(bridge) = &self.bridge {
            bridge.send(CoreCommand::LoadTrending);
        }
    }

    fn submit_search(&mut self, cx: &mut Cx, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        self.state.search.query = trimmed.to_string();
        self.state.search.searched_keyword = trimmed.to_string();
        self.state.search.searching = true;
        self.state.search.error = None;
        self.state.search.results.clear();
        if let Some(bridge) = &self.bridge {
            bridge.send(CoreCommand::SearchVideos {
                keyword: trimmed.to_string(),
                page: 1,
            });
        }
        self.sync_search_ui(cx);
        self.ui.redraw(cx);
    }

    fn submit_cookie_import(&mut self, cx: &mut Cx, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.state.auth.error = Some("请先粘贴 Cookie 请求头".to_string());
            self.sync_login_ui(cx);
            self.ui.redraw(cx);
            return;
        }
        self.state.auth.busy = true;
        self.state.auth.error = None;
        if let Some(bridge) = &self.bridge {
            bridge.send(CoreCommand::ImportCookie {
                raw_header: trimmed.to_string(),
            });
        }
        self.sync_login_ui(cx);
        self.ui.redraw(cx);
    }

    fn request_comments(&mut self, aid: u64, sort: CommentSortMode) {
        if aid == 0 {
            return;
        }
        self.state.player.comments_loading = true;
        if let Some(bridge) = &self.bridge {
            bridge.send(CoreCommand::LoadComments { aid, sort, page: 1 });
        }
    }

    fn switch_comment_sort(&mut self, cx: &mut Cx, sort: CommentSortMode) {
        self.state.player.comment_sort = sort;
        let aid = self
            .state
            .player
            .detail
            .as_ref()
            .map(|d| d.aid)
            .or_else(|| self.state.player.active_card.as_ref().map(|c| c.aid))
            .unwrap_or(0);
        self.request_comments(aid, sort);
        let hot_col = if sort == CommentSortMode::Hot {
            palette::CYAN_SHEEN
        } else {
            palette::TEXT_MUTED
        };
        let time_col = if sort == CommentSortMode::Time {
            palette::CYAN_SHEEN
        } else {
            palette::TEXT_MUTED
        };
        let mut h = self.ui.label(cx, ids!(c_sort_hot_label));
        let mut t = self.ui.label(cx, ids!(c_sort_time_label));
        script_apply_eval!(cx, h, { draw_text +: { color: #(hot_col) } });
        script_apply_eval!(cx, t, { draw_text +: { color: #(time_col) } });
        self.ui.redraw(cx);
    }

    fn switch_root_pivot(&mut self, cx: &mut Cx, pivot: RootPivot) {
        let prev = self.state.active_pivot;
        self.state.active_pivot = pivot;
        self.pivot_parallax_target = Self::pivot_anchor_offset(pivot);
        if pivot == RootPivot::Story {
            self.ui.view(cx, ids!(story_layer)).set_visible(cx, true);
            self.story_slide_target = 0.0;
            self.sync_story_ui(cx);
        } else if prev == RootPivot::Story {
            self.story_slide_target = -self.state.viewport_width;
        }
        if pivot == RootPivot::Discover {
            self.state.search_dock_tucked = false;
        }
        self.last_anim_time = None;
        self.anim_next_frame = cx.new_next_frame();
        self.sync_navigation(cx);
        self.ui.redraw(cx);
    }

    fn switch_channel(&mut self, cx: &mut Cx, channel: DiscoverChannel) {
        if self.state.active_channel == channel {
            return;
        }
        let dir = if channel.index() > self.state.active_channel.index() {
            1.0
        } else {
            -1.0
        };
        self.state.active_channel = channel;
        if !self.state.feed(channel).requested_once {
            self.request_channel(channel, 1, false);
        }
        // 180ms directional slide animation (interruptible).
        self.channel_slide_offset = dir * 28.0;
        self.apply_channel_slide(cx);
        self.sync_subchannel_bar(cx);
        self.last_anim_time = None;
        self.anim_next_frame = cx.new_next_frame();
        self.ui.redraw(cx);
    }

    fn switch_library_segment(&mut self, cx: &mut Cx, seg: LibrarySegment) {
        self.state.library_segment = seg;
        self.sync_library_segments(cx);
        self.ui.redraw(cx);
    }

    fn open_settings(&mut self, cx: &mut Cx) {
        self.state.overlay = OverlayPage::Settings;
        self.sync_settings_ui(cx);
        let reduce = !self.state.settings.turnstile_3d;
        if let Some(mut ts) = self
            .ui
            .widget(cx, ids!(settings_turnstile))
            .borrow_mut::<TurnstileView>()
        {
            ts.set_reduce_motion(reduce);
            ts.start_enter(cx);
        }
        self.ui.redraw(cx);
    }

    fn open_player(&mut self, cx: &mut Cx, card: FeedCard) {
        self.state.overlay = OverlayPage::Player;
        self.state.record_history(&card);
        self.populate_player_from_card(cx, &card, true);
        self.sync_player_ui(cx);
        let reduce = !self.state.settings.turnstile_3d;
        if let Some(mut ts) = self
            .ui
            .widget(cx, ids!(player_turnstile))
            .borrow_mut::<TurnstileView>()
        {
            ts.set_reduce_motion(reduce);
            ts.start_enter(cx);
        }
        self.last_player_tick = None;
        self.anim_next_frame = cx.new_next_frame();
        self.ui.redraw(cx);
    }

    fn populate_player_from_card(&mut self, cx: &mut Cx, card: &FeedCard, fetch_remote: bool) {
        self.state.player.active_card = Some(card.clone());
        self.state.player.detail = None;
        self.state.player.detail_loading = fetch_remote && !card.bvid.is_empty();
        self.state.player.error = None;
        self.state.player.active_tab = PlayerTab::Intro;
        self.state.player.selected_part = 0;
        self.state.player.liked = false;
        self.state.player.coined = false;
        self.state.player.faved = false;
        self.state.player.followed = false;
        self.state.player.playhead_ms = 12_000;
        self.state.player.duration_ms = (card.duration_secs.saturating_mul(1000)).max(60_000) as u32;
        if self.state.player.comments.is_empty() {
            self.state.player.comments = fallback_comments();
        }
        if fetch_remote && !card.bvid.is_empty() {
            if let Some(bridge) = &self.bridge {
                bridge.send(CoreCommand::LoadVideoDetail {
                    bvid: card.bvid.clone(),
                });
            }
        }
        if fetch_remote
            && !card.cover_url.is_empty()
            && !self.state.covers.contains_key(&card.cover_url)
            && !self.state.in_flight_covers.contains(&card.cover_url)
        {
            self.state.in_flight_covers.insert(card.cover_url.clone());
            if let Some(bridge) = &self.bridge {
                bridge.send(CoreCommand::FetchCover {
                    url: card.cover_url.clone(),
                });
            }
        }
        self.step_zig_danmaku(cx);
    }

    fn open_search(&mut self, cx: &mut Cx) {
        self.state.overlay = OverlayPage::Search;
        self.request_trending_if_needed();
        self.sync_search_ui(cx);
        self.sync_navigation(cx);
        self.ui.redraw(cx);
    }

    fn open_login(&mut self, cx: &mut Cx) {
        self.state.overlay = OverlayPage::Login;
        self.sync_login_ui(cx);
        self.sync_navigation(cx);
        self.ui.redraw(cx);
    }

    fn close_overlay(&mut self, cx: &mut Cx) {
        let prev = self.state.overlay;
        self.state.overlay = OverlayPage::None;
        self.snap_search_hairline_accent(cx, false);
        let reduce = !self.state.settings.turnstile_3d;
        match prev {
            OverlayPage::Settings => {
                if let Some(mut ts) = self
                    .ui
                    .widget(cx, ids!(settings_turnstile))
                    .borrow_mut::<TurnstileView>()
                {
                    ts.set_reduce_motion(reduce);
                    ts.start_exit(cx);
                }
            }
            OverlayPage::Player => {
                if let Some(mut ts) = self
                    .ui
                    .widget(cx, ids!(player_turnstile))
                    .borrow_mut::<TurnstileView>()
                {
                    ts.set_reduce_motion(reduce);
                    ts.start_exit(cx);
                }
            }
            _ => {}
        }
        self.sync_navigation(cx);
        self.ui.redraw(cx);
    }

    fn show_toast(&mut self, cx: &mut Cx, msg: &str) {
        self.state.toast_message = Some(msg.to_string());
        self.state.toast_until = Some(Instant::now() + TOAST_DURATION);
        self.ui.label(cx, ids!(toast_label)).set_text(cx, msg);
        self.ui.view(cx, ids!(toast_layer)).set_visible(cx, true);
        self.anim_next_frame = cx.new_next_frame();
        self.ui.redraw(cx);
    }

    fn tapped(&self, cx: &mut Cx, event: &Event, path: &[LiveId]) -> bool {
        let area = self.ui.view(cx, path).area();
        if area == Area::Empty {
            return false;
        }
        if let Hit::FingerUp(fe) = event.hits(cx, area) {
            return fe.is_over && fe.was_tap();
        }
        false
    }

    fn apply_safe_areas(&mut self, cx: &mut Cx) {
        let top = self.state.safe_top;
        let bottom = self.state.safe_bottom.max(24.0);
        for id in [
            ids!(safe_top_spacer),
            ids!(story_safe_top),
            ids!(settings_safe_top),
            ids!(player_safe_top),
            ids!(search_overlay_safe_top),
            ids!(login_safe_top),
        ] {
            let mut v = self.ui.view(cx, id);
            script_apply_eval!(cx, v, { height: #(top) });
        }
        let mut search_pad = self.ui.view(cx, ids!(search_safe_bottom_pad));
        script_apply_eval!(cx, search_pad, { height: #(bottom) });
        for id in [
            ids!(settings_safe_bottom),
            ids!(player_safe_bottom),
            ids!(search_overlay_safe_bottom),
            ids!(login_safe_bottom),
        ] {
            let mut v = self.ui.view(cx, id);
            script_apply_eval!(cx, v, { height: #(self.state.safe_bottom) });
        }
    }

    fn apply_player_stage_height(&mut self, cx: &mut Cx) {
        let h = self.state.player_stage_height;
        let mut stage = self.ui.view(cx, ids!(player_stage));
        script_apply_eval!(cx, stage, { height: #(h) });
    }

    fn pivot_anchor_offset(pivot: RootPivot) -> f64 {
        let shown = if pivot == RootPivot::Story {
            RootPivot::Discover
        } else {
            pivot
        };
        -(shown.index() as f64) * PIVOT_TAB_STRIDE
    }

    fn apply_pivot_parallax(&mut self, cx: &mut Cx) {
        let offset = 14.0 + self.pivot_parallax_offset;
        let mut track = self.ui.view(cx, ids!(pivot_header_track));
        script_apply_eval!(cx, track, {
            use mod.prelude.widgets.*
            margin: Inset { left: #(offset) right: 0 top: 0 bottom: 0 }
        });
    }

    fn sync_story_layer_position(&mut self, cx: &mut Cx) {
        let left = self.story_slide_offset;
        let right = -left;
        let mut layer = self.ui.view(cx, ids!(story_layer));
        script_apply_eval!(cx, layer, {
            use mod.prelude.widgets.*
            margin: Inset { left: #(left) right: #(right) top: 0 bottom: 0 }
        });
    }

    fn apply_channel_slide(&mut self, cx: &mut Cx) {
        let left = self.channel_slide_offset;
        let right = -left;
        let mut wrap = self.ui.view(cx, ids!(feed_slide_wrap));
        script_apply_eval!(cx, wrap, {
            use mod.prelude.widgets.*
            margin: Inset { left: #(left) right: #(right) top: 0 bottom: 0 }
        });
    }

    fn snap_search_hairline_accent(&mut self, cx: &mut Cx, active: bool) {
        let col = if active {
            palette::CYAN
        } else {
            palette::HAIRLINE_STRONG
        };
        let h = if active { 1.5 } else { 1.0 };
        let mut line = self.ui.view(cx, ids!(search_hairline));
        script_apply_eval!(cx, line, {
            height: #(h)
            draw_bg +: { color: #(col) }
        });
    }

    fn sync_search_dock_visibility(&mut self, cx: &mut Cx) {
        let show = self.state.active_pivot == RootPivot::Discover
            && self.state.overlay == OverlayPage::None
            && !self.state.search_dock_tucked;
        self.ui
            .view(cx, ids!(search_dock_align))
            .set_visible(cx, show);
    }

    fn sync_navigation(&mut self, cx: &mut Cx) {
        let active = self.state.active_pivot;
        let shown_main = if active == RootPivot::Story {
            RootPivot::Discover
        } else {
            active
        };

        self.ui
            .view(cx, ids!(subchannel_bar))
            .set_visible(cx, shown_main == RootPivot::Discover);
        self.ui
            .view(cx, ids!(page_discover))
            .set_visible(cx, shown_main == RootPivot::Discover);
        self.ui
            .view(cx, ids!(page_dynamic))
            .set_visible(cx, shown_main == RootPivot::Dynamic);
        self.ui
            .view(cx, ids!(page_library))
            .set_visible(cx, shown_main == RootPivot::Library);
        self.ui
            .view(cx, ids!(page_profile))
            .set_visible(cx, shown_main == RootPivot::Profile);

        // Toggle active/idle Source Han Sans weight labels (300 Light #xFFFFFF vs 200 ExtraLight #x474B52).
        for (p, on_id, off_id) in [
            (
                RootPivot::Discover,
                ids!(pivot_discover_on_wrap),
                ids!(pivot_discover_off_wrap),
            ),
            (
                RootPivot::Dynamic,
                ids!(pivot_dynamic_on_wrap),
                ids!(pivot_dynamic_off_wrap),
            ),
            (
                RootPivot::Library,
                ids!(pivot_library_on_wrap),
                ids!(pivot_library_off_wrap),
            ),
            (
                RootPivot::Profile,
                ids!(pivot_profile_on_wrap),
                ids!(pivot_profile_off_wrap),
            ),
        ] {
            let is_on = shown_main == p;
            self.ui.view(cx, on_id).set_visible(cx, is_on);
            self.ui.view(cx, off_id).set_visible(cx, !is_on);
        }

        // Story layer visibility.
        if active == RootPivot::Story {
            self.ui.view(cx, ids!(story_layer)).set_visible(cx, true);
        }

        // Overlays.
        self.ui
            .view(cx, ids!(search_overlay))
            .set_visible(cx, self.state.overlay == OverlayPage::Search);
        self.ui
            .view(cx, ids!(login_overlay))
            .set_visible(cx, self.state.overlay == OverlayPage::Login);

        self.sync_search_dock_visibility(cx);
    }

    fn sync_subchannel_bar(&mut self, cx: &mut Cx) {
        let active = self.state.active_channel;
        for (ch, on_id, off_id, bar_id) in [
            (
                DiscoverChannel::Recommend,
                ids!(sub_recommend_on_wrap),
                ids!(sub_recommend_off_wrap),
                ids!(sub_recommend_bar),
            ),
            (
                DiscoverChannel::Popular,
                ids!(sub_popular_on_wrap),
                ids!(sub_popular_off_wrap),
                ids!(sub_popular_bar),
            ),
            (
                DiscoverChannel::Partition,
                ids!(sub_partition_on_wrap),
                ids!(sub_partition_off_wrap),
                ids!(sub_partition_bar),
            ),
            (
                DiscoverChannel::Live,
                ids!(sub_live_on_wrap),
                ids!(sub_live_off_wrap),
                ids!(sub_live_bar),
            ),
        ] {
            let is_on = ch == active;
            self.ui.view(cx, on_id).set_visible(cx, is_on);
            self.ui.view(cx, off_id).set_visible(cx, !is_on);
            let bar_col = if is_on {
                palette::CYAN
            } else {
                palette::TRANSPARENT
            };
            let mut bar = self.ui.view(cx, bar_id);
            script_apply_eval!(cx, bar, { draw_bg +: { color: #(bar_col) } });
        }
    }

    fn sync_library_segments(&mut self, cx: &mut Cx) {
        let active = self.state.library_segment;
        for (seg, lbl_id, bar_id) in [
            (
                LibrarySegment::History,
                ids!(seg_history_label),
                ids!(seg_history_bar),
            ),
            (
                LibrarySegment::Bangumi,
                ids!(seg_bangumi_label),
                ids!(seg_bangumi_bar),
            ),
            (
                LibrarySegment::Favorites,
                ids!(seg_favorites_label),
                ids!(seg_favorites_bar),
            ),
            (
                LibrarySegment::Offline,
                ids!(seg_offline_label),
                ids!(seg_offline_bar),
            ),
        ] {
            let is_on = seg == active;
            let text_col = if is_on {
                palette::TEXT_PURE
            } else {
                palette::TEXT_SUBTLE
            };
            let bar_col = if is_on {
                palette::CYAN
            } else {
                palette::TRANSPARENT
            };
            let mut lbl = self.ui.label(cx, lbl_id);
            script_apply_eval!(cx, lbl, { draw_text +: { color: #(text_col) } });
            let mut bar = self.ui.view(cx, bar_id);
            script_apply_eval!(cx, bar, { draw_bg +: { color: #(bar_col) } });
        }
        self.ui
            .label(cx, ids!(library_empty_title))
            .set_text(cx, active.empty_heading());
        self.ui
            .label(cx, ids!(library_empty_hint))
            .set_text(cx, active.empty_hint());
    }

    fn sync_settings_ui(&mut self, cx: &mut Cx) {
        let t_turn = self.ui.view(cx, ids!(toggle_turnstile));
        set_wp_toggle_visual(cx, t_turn, self.state.settings.turnstile_3d);
        let t_hide = self.ui.view(cx, ids!(toggle_search_hide));
        set_wp_toggle_visual(cx, t_hide, self.state.settings.search_auto_hide);
        let t_land = self.ui.view(cx, ids!(toggle_landscape));
        set_wp_toggle_visual(cx, t_land, self.state.settings.landscape_top_social);
        let t_back = self.ui.view(cx, ids!(toggle_double_back));
        set_wp_toggle_visual(cx, t_back, self.state.settings.double_back_exit);
    }

    fn sync_profile_ui(&mut self, cx: &mut Cx) {
        if let Some(name) = &self.state.auth.logged_in_name {
            self.ui.label(cx, ids!(profile_name)).set_text(cx, name);
            let sub = match self.state.auth.logged_in_mid {
                Some(mid) => format!("UID {mid}  会话已在内存隔离"),
                None => "已登录  会话已在内存隔离".to_string(),
            };
            self.ui.label(cx, ids!(profile_sub)).set_text(cx, &sub);
            self.ui
                .view(cx, ids!(profile_login_btn))
                .set_visible(cx, false);
            self.ui
                .view(cx, ids!(profile_logout_btn))
                .set_visible(cx, true);
        } else {
            self.ui.label(cx, ids!(profile_name)).set_text(cx, "未登录");
            self.ui
                .label(cx, ids!(profile_sub))
                .set_text(cx, "游客模式，登录后同步收藏与历史");
            self.ui
                .view(cx, ids!(profile_login_btn))
                .set_visible(cx, true);
            self.ui
                .view(cx, ids!(profile_logout_btn))
                .set_visible(cx, false);
        }
    }

    fn current_story_card(&self) -> Option<FeedCard> {
        let cards = &self.state.feed(self.state.active_channel).cards;
        cards
            .get(self.state.story.index % cards.len().max(1))
            .cloned()
    }

    fn sync_story_ui(&mut self, cx: &mut Cx) {
        let fallback = fallback_preview_card();
        let card = self.current_story_card().unwrap_or(fallback);
        let total = self.state.feed(self.state.active_channel).cards.len().max(1);
        let idx_text = format!("{} / {}", (self.state.story.index % total) + 1, total);
        self.ui
            .label(cx, ids!(story_index_label))
            .set_text(cx, &idx_text);
        self.ui
            .label(cx, ids!(story_up_label))
            .set_text(cx, &format!("@{}", strip_middle_dots(&card.up_name)));
        self.ui
            .label(cx, ids!(story_title_label))
            .set_text(cx, &strip_middle_dots(&card.title));

        self.ui
            .view(cx, ids!(story_like_off))
            .set_visible(cx, !self.state.story.liked);
        self.ui
            .view(cx, ids!(story_like_on))
            .set_visible(cx, self.state.story.liked);
        self.ui
            .label(cx, ids!(story_like_label))
            .set_text(cx, if self.state.story.liked { "已赞" } else { "赞" });
        self.ui
            .view(cx, ids!(story_fav_off))
            .set_visible(cx, !self.state.story.faved);
        self.ui
            .view(cx, ids!(story_fav_on))
            .set_visible(cx, self.state.story.faved);

        let prog_w = (self.state.viewport_width * self.state.story.progress as f64).max(24.0);
        let mut fill = self.ui.view(cx, ids!(story_progress_fill));
        script_apply_eval!(cx, fill, { width: #(prog_w) });

        let placeholder = self.ui.view(cx, ids!(story_bg_placeholder));
        let blur_ref = self.ui.image(cx, ids!(story_blur_bg));
        let blur_scrim = self.ui.view(cx, ids!(story_blur_scrim));
        let main_ref = self.ui.image(cx, ids!(story_main_img));
        let portrait_ref = self.ui.image(cx, ids!(story_portrait_img));
        if let Some(tex) = self.state.covers.get(&card.cover_url).cloned() {
            placeholder.set_visible(cx, false);
            if tex.is_portrait {
                main_ref.set_visible(cx, false);
                blur_ref.set_visible(cx, false);
                blur_scrim.set_visible(cx, false);
                portrait_ref.set_visible(cx, true);
                if let Some(mut img) = portrait_ref.borrow_mut() {
                    img.set_texture(Some(tex.main), 0);
                }
            } else {
                portrait_ref.set_visible(cx, false);
                main_ref.set_visible(cx, true);
                if let Some(mut img) = main_ref.borrow_mut() {
                    img.set_texture(Some(tex.main.clone()), 0);
                }
                let bg_tex = tex.blur.unwrap_or(tex.main);
                blur_ref.set_visible(cx, true);
                blur_scrim.set_visible(cx, true);
                if let Some(mut img) = blur_ref.borrow_mut() {
                    img.set_texture(Some(bg_tex), 0);
                }
            }
        } else {
            placeholder.set_visible(cx, true);
            blur_ref.set_visible(cx, false);
            blur_scrim.set_visible(cx, false);
            main_ref.set_visible(cx, false);
            portrait_ref.set_visible(cx, false);
            if !card.cover_url.is_empty()
                && !self.state.in_flight_covers.contains(&card.cover_url)
                && !self.state.failed_covers.contains(&card.cover_url)
            {
                self.state.in_flight_covers.insert(card.cover_url.clone());
                if let Some(bridge) = &self.bridge {
                    bridge.send(CoreCommand::FetchCover {
                        url: card.cover_url.clone(),
                    });
                }
            }
        }
    }

    fn sync_player_cover(&mut self, cx: &mut Cx) {
        let img_ref = self.ui.image(cx, ids!(player_cover_img));
        let cover_url = self
            .state
            .player
            .detail
            .as_ref()
            .map(|d| d.cover_url.as_str())
            .or_else(|| self.state.player.active_card.as_ref().map(|c| c.cover_url.as_str()))
            .unwrap_or("");
        if let Some(tex) = self.state.covers.get(cover_url).cloned() {
            img_ref.set_visible(cx, true);
            if let Some(mut img) = img_ref.borrow_mut() {
                img.set_texture(Some(tex.main), 0);
            }
        } else {
            img_ref.set_visible(cx, false);
        }
    }

    fn sync_player_ui(&mut self, cx: &mut Cx) {
        self.sync_player_cover(cx);
        let fallback = fallback_preview_card();
        let (title, up_name, view_count, danmaku_count, desc, like_c, coin_c, fav_c, share_c) =
            if let Some(d) = &self.state.player.detail {
                (
                    d.title.as_str(),
                    d.up_name.as_str(),
                    d.view_count,
                    d.danmaku_count,
                    d.desc.as_str(),
                    d.like_count,
                    d.coin_count,
                    d.fav_count,
                    d.share_count,
                )
            } else {
                let c = self.state.player.active_card.as_ref().unwrap_or(&fallback);
                (
                    c.title.as_str(),
                    c.up_name.as_str(),
                    c.view_count,
                    c.danmaku_count,
                    "正在加载视频详情与分 P 信息",
                    (c.view_count / 18).max(120),
                    (c.view_count / 64).max(40),
                    (c.view_count / 42).max(60),
                    (c.view_count / 120).max(16),
                )
            };

        let clean_title = strip_middle_dots(title);
        self.ui
            .label(cx, ids!(player_stage_title))
            .set_text(cx, &truncate_display_width(&clean_title, 26));
        self.ui
            .label(cx, ids!(p_info_title))
            .set_text(cx, &clean_title);

        let meta = format!(
            "{} 次播放   {} 条弹幕",
            format_count_cn(view_count),
            format_count_cn(danmaku_count)
        );
        self.ui.label(cx, ids!(p_info_meta)).set_text(cx, &meta);
        self.ui.label(cx, ids!(p_info_desc)).set_text(
            cx,
            &truncate_display_width(&strip_middle_dots(desc), 88),
        );

        let clean_up = strip_middle_dots(up_name);
        self.ui.label(cx, ids!(p_up_name)).set_text(cx, &clean_up);
        let init = clean_up
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "U".to_string());
        self.ui.label(cx, ids!(p_up_initial)).set_text(cx, &init);

        self.ui.label(cx, ids!(p_follow_label)).set_text(
            cx,
            if self.state.player.followed {
                "已关注"
            } else {
                "+ 关注"
            },
        );
        let mut f_btn = self.ui.view(cx, ids!(p_follow_btn));
        let f_border = if self.state.player.followed {
            palette::HAIRLINE_STRONG
        } else {
            palette::CYAN
        };
        script_apply_eval!(cx, f_btn, { draw_bg +: { border_color: #(f_border) } });

        // Action counts & active states.
        self.ui
            .view(cx, ids!(p_like_off))
            .set_visible(cx, !self.state.player.liked);
        self.ui
            .view(cx, ids!(p_like_on))
            .set_visible(cx, self.state.player.liked);
        self.ui.label(cx, ids!(p_like_count)).set_text(
            cx,
            &format_count_cn(like_c + u64::from(self.state.player.liked)),
        );

        self.ui
            .view(cx, ids!(p_coin_off))
            .set_visible(cx, !self.state.player.coined);
        self.ui
            .view(cx, ids!(p_coin_on))
            .set_visible(cx, self.state.player.coined);
        self.ui.label(cx, ids!(p_coin_count)).set_text(
            cx,
            &format_count_cn(coin_c + u64::from(self.state.player.coined)),
        );

        self.ui
            .view(cx, ids!(p_fav_off))
            .set_visible(cx, !self.state.player.faved);
        self.ui
            .view(cx, ids!(p_fav_on))
            .set_visible(cx, self.state.player.faved);
        self.ui.label(cx, ids!(p_fav_count)).set_text(
            cx,
            &format_count_cn(fav_c + u64::from(self.state.player.faved)),
        );
        self.ui
            .label(cx, ids!(p_share_count))
            .set_text(cx, &format_count_cn(share_c));

        let c_count = self.state.player.comments.len();
        self.ui
            .label(cx, ids!(p_tab_comments_count))
            .set_text(cx, &c_count.to_string());
        self.ui
            .label(cx, ids!(c_sort_count))
            .set_text(cx, &format!("评论 {c_count}"));

        // Related recommendations (up to 3 frameless lines).
        let rel = self
            .state
            .player
            .detail
            .as_ref()
            .map(|d| d.related.as_slice())
            .unwrap_or(&[]);
        let rel_slots = [
            (
                ids!(p_related_0),
                ids!(p_rel_0_title),
                ids!(p_rel_0_up),
                ids!(p_related_0),
            ),
            (
                ids!(p_related_1),
                ids!(p_rel_1_title),
                ids!(p_rel_1_up),
                ids!(p_rel_1_div),
            ),
            (
                ids!(p_related_2),
                ids!(p_rel_2_title),
                ids!(p_rel_2_up),
                ids!(p_related_2),
            ),
        ];
        for (i, (row_id, t_id, u_id, div_id)) in rel_slots.into_iter().enumerate() {
            if let Some(item) = rel.get(i) {
                self.ui.view(cx, row_id).set_visible(cx, true);
                if i == 1 {
                    self.ui.view(cx, div_id).set_visible(cx, true);
                }
                self.ui
                    .label(cx, t_id)
                    .set_text(cx, &truncate_display_width(&strip_middle_dots(&item.title), 44));
                self.ui.label(cx, u_id).set_text(
                    cx,
                    &format!(
                        "{}   {} 次观看",
                        strip_middle_dots(&item.up_name),
                        format_count_cn(item.view_count)
                    ),
                );
            } else if i > 0 {
                self.ui.view(cx, row_id).set_visible(cx, false);
                if i == 1 {
                    self.ui.view(cx, div_id).set_visible(cx, false);
                }
            }
        }

        self.sync_player_parts(cx);
        self.sync_player_tabs(cx);
        self.sync_player_progress_ui(cx);
    }

    fn sync_player_parts(&mut self, cx: &mut Cx) {
        let sel = self.state.player.selected_part;
        for (i, (lbl_id, bar_id)) in [
            (ids!(p_part_0_label), ids!(p_part_0_bar)),
            (ids!(p_part_1_label), ids!(p_part_1_bar)),
            (ids!(p_part_2_label), ids!(p_part_2_bar)),
            (ids!(p_part_3_label), ids!(p_part_3_bar)),
        ]
        .into_iter()
        .enumerate()
        {
            let is_on = i == sel;
            let txt_col = if is_on {
                palette::TEXT_PURE
            } else {
                palette::TEXT_SUBTLE
            };
            let bar_col = if is_on {
                palette::CYAN
            } else {
                palette::TRANSPARENT
            };
            let mut l = self.ui.label(cx, lbl_id);
            script_apply_eval!(cx, l, { draw_text +: { color: #(txt_col) } });
            let mut b = self.ui.view(cx, bar_id);
            script_apply_eval!(cx, b, { draw_bg +: { color: #(bar_col) } });
        }
    }

    fn sync_player_tabs(&mut self, cx: &mut Cx) {
        let intro = self.state.player.active_tab == PlayerTab::Intro;
        self.ui
            .view(cx, ids!(player_intro_pane))
            .set_visible(cx, intro);
        self.ui
            .view(cx, ids!(player_comments_pane))
            .set_visible(cx, !intro);

        let i_col = if intro {
            palette::TEXT_PURE
        } else {
            palette::TEXT_SUBTLE
        };
        let c_col = if !intro {
            palette::TEXT_PURE
        } else {
            palette::TEXT_SUBTLE
        };
        let i_bar = if intro {
            palette::CYAN
        } else {
            palette::TRANSPARENT
        };
        let c_bar = if !intro {
            palette::CYAN
        } else {
            palette::TRANSPARENT
        };
        let mut il = self.ui.label(cx, ids!(p_tab_intro_label));
        let mut cl = self.ui.label(cx, ids!(p_tab_comments_label));
        let mut ib = self.ui.view(cx, ids!(p_tab_intro_bar));
        let mut cb = self.ui.view(cx, ids!(p_tab_comments_bar));
        script_apply_eval!(cx, il, { draw_text +: { color: #(i_col) } });
        script_apply_eval!(cx, cl, { draw_text +: { color: #(c_col) } });
        script_apply_eval!(cx, ib, { draw_bg +: { color: #(i_bar) } });
        script_apply_eval!(cx, cb, { draw_bg +: { color: #(c_bar) } });

        let dm_on = self.state.player.danmaku_enabled;
        let dm_col = if dm_on {
            palette::CYAN
        } else {
            palette::TEXT_MUTED
        };
        let mut dm_lbl = self.ui.label(cx, ids!(p_danmaku_toggle_label));
        dm_lbl.set_text(cx, if dm_on { "弹幕开" } else { "弹幕关" });
        script_apply_eval!(cx, dm_lbl, { draw_text +: { color: #(dm_col) } });
    }

    fn sync_player_progress_ui(&mut self, cx: &mut Cx) {
        self.ui
            .view(cx, ids!(player_icon_pause))
            .set_visible(cx, self.state.player.playing);
        self.ui
            .view(cx, ids!(player_icon_play))
            .set_visible(cx, !self.state.player.playing);

        let cur_s = u64::from(self.state.player.playhead_ms / 1000);
        let dur_s = u64::from(self.state.player.duration_ms.max(1000) / 1000);
        let time_str = format!("{} / {}", format_duration(cur_s), format_duration(dur_s));
        self.ui
            .label(cx, ids!(player_time_label))
            .set_text(cx, &time_str);

        let speed_str = format!("{}x", SPEED_OPTIONS[self.state.player.speed_idx]);
        self.ui
            .label(cx, ids!(player_speed_label))
            .set_text(cx, &speed_str);
        self.ui
            .label(cx, ids!(player_quality_label))
            .set_text(cx, QUALITY_OPTIONS[self.state.player.quality_idx]);

        let ratio = (cur_s as f64 / dur_s.max(1) as f64).clamp(0.0, 1.0);
        let fill_w = (self.state.viewport_width * ratio).max(4.0);
        let mut fill = self.ui.view(cx, ids!(player_progress_fill));
        script_apply_eval!(cx, fill, { width: #(fill_w) });
    }

    /// Steps real `lan_zig_ffi::DanmakuEngine` and positions 5 borderless overlay labels.
    fn step_zig_danmaku(&mut self, cx: &mut Cx) {
        let slots = [
            (ids!(dm_slot_0_wrap), ids!(dm_slot_0)),
            (ids!(dm_slot_1_wrap), ids!(dm_slot_1)),
            (ids!(dm_slot_2_wrap), ids!(dm_slot_2)),
            (ids!(dm_slot_3_wrap), ids!(dm_slot_3)),
            (ids!(dm_slot_4_wrap), ids!(dm_slot_4)),
        ];
        if !self.state.player.danmaku_enabled {
            for (wrap_id, _) in slots {
                self.ui.view(cx, wrap_id).set_visible(cx, false);
            }
            return;
        }

        let mut lines: Vec<DanmakuOverlayLine> = Vec::new();
        let min_y = f64::from(DANMAKU_TOP_MARGIN);
        let max_y = (self.state.player_stage_height
            - f64::from(DANMAKU_BOTTOM_MARGIN)
            - f64::from(DANMAKU_LINE_HEIGHT))
        .max(min_y);
        if let Some(engine) = &mut self.danmaku_engine {
            if let Ok(placements) = engine.step(self.state.player.playhead_ms) {
                for p in placements.into_iter().take(5) {
                    let idx = (p.id.saturating_sub(1) as usize) % DEFAULT_DANMAKU_TEXTS.len();
                    lines.push(DanmakuOverlayLine {
                        text: DEFAULT_DANMAKU_TEXTS[idx].to_string(),
                        x: (p.x as f64).clamp(8.0, (self.state.viewport_width - 120.0).max(20.0)),
                        y: (p.y as f64).clamp(min_y, max_y),
                        color_rgb: p.color_rgb,
                        alpha: p.alpha.max(0.75),
                    });
                }
            }
        }
        // Fallback steady spacing inside clear mid-band before first danmaku window crosses center.
        if lines.is_empty() {
            lines.push(DanmakuOverlayLine {
                text: DEFAULT_DANMAKU_TEXTS[0].to_string(),
                x: 24.0,
                y: (min_y + 12.0).min(max_y),
                color_rgb: 0xFFFFFF,
                alpha: 0.88,
            });
            lines.push(DanmakuOverlayLine {
                text: DEFAULT_DANMAKU_TEXTS[2].to_string(),
                x: 112.0,
                y: (min_y + 48.0).min(max_y),
                color_rgb: 0x38BDF8,
                alpha: 0.84,
            });
        }

        self.state.player.danmaku_lines = lines;
        for (i, (wrap_id, lbl_id)) in slots.into_iter().enumerate() {
            if let Some(line) = self.state.player.danmaku_lines.get(i) {
                let mut wrap = self.ui.view(cx, wrap_id);
                wrap.set_visible(cx, true);
                let mut lbl = self.ui.label(cx, lbl_id);
                lbl.set_text(cx, &line.text);
                let col = hex_rgb_to_vec4(line.color_rgb, line.alpha);
                let x = line.x;
                let y = line.y;
                script_apply_eval!(cx, wrap, {
                    use mod.prelude.widgets.*
                    margin: Inset { left: #(x) top: #(y) right: 0 bottom: 0 }
                });
                script_apply_eval!(cx, lbl, {
                    draw_text +: { color: #(col) }
                });
            } else {
                self.ui.view(cx, wrap_id).set_visible(cx, false);
            }
        }
    }

    fn seed_search_hot_words(&mut self, cx: &mut Cx) {
        self.state.search.hot_words = fallback_hot_words();
        self.sync_hot_words_ui(cx);
    }

    fn sync_hot_words_ui(&mut self, cx: &mut Cx) {
        let lbl_ids = [
            ids!(hot_word_0_lbl),
            ids!(hot_word_1_lbl),
            ids!(hot_word_2_lbl),
            ids!(hot_word_3_lbl),
            ids!(hot_word_4_lbl),
            ids!(hot_word_5_lbl),
        ];
        for (i, id) in lbl_ids.into_iter().enumerate() {
            if let Some(w) = self.state.search.hot_words.get(i) {
                self.ui
                    .label(cx, id)
                    .set_text(cx, &truncate_display_width(&strip_middle_dots(&w.show_name), 13));
            }
        }
    }

    fn sync_search_ui(&mut self, cx: &mut Cx) {
        let show_hot =
            self.state.search.results.is_empty() && !self.state.search.searching;
        self.ui
            .view(cx, ids!(search_hot_section))
            .set_visible(cx, show_hot);

        let status = if self.state.search.searching {
            format!("正在搜索 “{}”", self.state.search.searched_keyword)
        } else if let Some(err) = &self.state.search.error {
            format!("搜索失败: {}", truncate_display_width(err, 42))
        } else if !self.state.search.searched_keyword.is_empty() {
            format!(
                "共 {} 条结果",
                self.state.search.results.len()
            )
        } else {
            String::new()
        };
        self.ui
            .label(cx, ids!(search_status_label))
            .set_text(cx, &status);
    }

    fn sync_login_ui(&mut self, cx: &mut Cx) {
        self.ui
            .label(cx, ids!(login_qr_status))
            .set_text(cx, &self.state.auth.qr_status_text);
        let url_text = self
            .state
            .auth
            .qr_challenge
            .as_ref()
            .map(|c| c.url.as_str())
            .unwrap_or("");
        self.ui
            .label(cx, ids!(login_qr_url))
            .set_text(cx, url_text);
        let err_text = self
            .state
            .auth
            .error
            .as_deref()
            .unwrap_or("");
        self.ui
            .label(cx, ids!(login_error_label))
            .set_text(cx, err_text);
    }
}
