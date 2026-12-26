// Top-level App state orchestration, theme switching, navigation, Turnstile control,
// preview hooks, and Tokio bridge event handling.
// SPDX-License-Identifier: GPL-3.0-only

use bili_core::api::discover::{rgba_to_bgra_u32, DiscoverChannel};
use bili_core::config::AppBrandConfig;
use lan_zig_ffi::MediaRingBuffer;
use makepad_widgets::*;

use crate::bridge::{CoreBridge, CoreCommand, CoreEvent};
use crate::state::{
    compute_cover_height, parse_preview_window_size, AppPage, AppState, CachedCoverTextures,
    LibrarySegment, PreviewConfig, UiIntent, CHANNELS,
};
use crate::turnstile::TurnstileView;
use crate::App;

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

impl App {
    pub fn startup(&mut self, cx: &mut Cx) {
        self.run_zig_smoke_check();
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
            self.state.viewport_width = win_w;
            self.state.card_cover_height = compute_cover_height(win_w);
        }
        self.state.theme = preview.theme;
        self.state.active_channel = preview.channel;
        self.state.simulate_safe_area = preview.simulate_safe_area;
        if preview.simulate_safe_area {
            self.state.safe_top = 28.0;
            self.state.safe_bottom = 16.0;
        }

        // Kick off active Discover channel load immediately on startup.
        self.request_channel(self.state.active_channel, 1, false);

        self.apply_safe_areas(cx);
        self.apply_theme(cx);
        self.sync_library_segments(cx);
        self.sync_pivot_bar(cx);
        self.sync_settings_ui(cx);

        if let Some(deg) = preview.turnstile_deg {
            self.state.active_page = AppPage::Settings;
            self.state.last_root_page = AppPage::Discover;
            self.sync_navigation(cx);
            if let Some(mut ts) = self
                .ui
                .widget(cx, ids!(settings_turnstile))
                .borrow_mut::<TurnstileView>()
            {
                ts.lock_preview_angle(cx, deg);
            }
        } else if preview.page == AppPage::Settings {
            self.state.active_page = AppPage::Settings;
            self.state.last_root_page = AppPage::Discover;
            self.sync_navigation(cx);
            if let Some(mut ts) = self
                .ui
                .widget(cx, ids!(settings_turnstile))
                .borrow_mut::<TurnstileView>()
            {
                ts.show_settled(cx);
            }
        } else {
            self.state.active_page = preview.page;
            self.state.last_root_page = preview.page;
            self.sync_navigation(cx);
            self.ui
                .widget(cx, ids!(settings_turnstile))
                .set_visible(cx, false);
        }

        self.ui.redraw(cx);
    }

    fn run_zig_smoke_check(&mut self) {
        let smoke = (|| -> Result<usize, String> {
            let mut ring = MediaRingBuffer::new(64 * 1024, 0)
                .map_err(|e| format!("初始化失败: {e:?}"))?;
            let payload = b"lan-zig-ffi-ok";
            let written = ring
                .write(0, payload)
                .map_err(|e| format!("写入失败: {e:?}"))?;
            let mut out = [0u8; 32];
            let read = ring
                .read_at(0, &mut out[..written])
                .map_err(|e| format!("读取失败: {e:?}"))?;
            if &out[..read] != payload {
                return Err("校验内容不一致".to_string());
            }
            Ok(64 * 1024)
        })();

        match smoke {
            Ok(cap) => {
                self.state.zig_ok = true;
                self.state.zig_status_text = format!("已验证 {} KiB 环形缓冲", cap / 1024);
            }
            Err(err) => {
                self.state.zig_ok = false;
                self.state.zig_status_text = err;
            }
        }
    }

    fn populate_brand_about(&mut self, cx: &mut Cx) {
        let brand = AppBrandConfig::current();
        self.ui
            .label(cx, ids!(about_name_value))
            .set_text(cx, brand.display_name);
        self.ui
            .label(cx, ids!(about_id_value))
            .set_text(cx, brand.package_id);
        self.ui
            .label(cx, ids!(about_repo_value))
            .set_text(cx, brand.repo_url);
        let note = format!(
            "{} 开源  版本 {}  协议参考 {}",
            brand.license, brand.version, brand.upstream_ref
        );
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
                            url,
                            CachedCoverTextures {
                                main: main_tex,
                                blur: blur_tex,
                                is_portrait: image.is_portrait,
                            },
                        );
                    } else {
                        self.state.failed_covers.insert(url);
                    }
                }
                CoreEvent::CoverFailed { url } => {
                    self.state.in_flight_covers.remove(&url);
                    self.state.failed_covers.insert(url);
                }
            }
        }

        self.ui.redraw(cx);
    }

    pub fn handle_geom_change(&mut self, cx: &mut Cx, ev: &WindowGeomChangeEvent) {
        let width = ev.new_geom.inner_size.x;
        if width > 100.0 {
            self.state.viewport_width = width;
            self.state.card_cover_height = compute_cover_height(width);
        }
        let insets = ev.new_geom.safe_area_insets;
        let sim_top = if self.state.simulate_safe_area {
            28.0
        } else {
            0.0
        };
        let sim_bottom = if self.state.simulate_safe_area {
            16.0
        } else {
            0.0
        };
        self.state.safe_top = insets.top.max(sim_top);
        self.state.safe_bottom = insets.bottom.max(sim_bottom);
        self.apply_safe_areas(cx);
        self.ui.redraw(cx);
    }

    pub fn handle_pivot_bounce_frame(&mut self, cx: &mut Cx, event: &Event) {
        if let Some(_ne) = self.bounce_next_frame.is_event(event) {
            let diff = self.state.pivot_bounce_target - self.state.pivot_bounce_offset;
            if diff.abs() < 0.3 {
                self.state.pivot_bounce_offset = self.state.pivot_bounce_target;
            } else {
                self.state.pivot_bounce_offset += diff * 0.28;
                self.bounce_next_frame = cx.new_next_frame();
            }
            let offset = self.state.pivot_bounce_offset;
            let mut pivot_row = self.ui.view(cx, ids!(pivot_scroll_row));
            script_apply_eval!(cx, pivot_row, {
                use mod.prelude.widgets.*
                margin: Inset { left: #(offset) top: 0 right: 0 bottom: 0 }
            });
            self.ui.redraw(cx);
        }
    }

    pub fn handle_ui_hits(&mut self, cx: &mut Cx, event: &Event) {
        if self.state.active_page == AppPage::Settings {
            if self.tapped(cx, event, ids!(settings_back_btn)) {
                self.close_settings(cx);
            } else if self.tapped(cx, event, ids!(row_toggle_theme)) {
                self.state.theme = self.state.theme.toggle();
                self.apply_theme(cx);
                self.sync_settings_ui(cx);
                self.ui.redraw(cx);
            } else if self.tapped(cx, event, ids!(row_toggle_landscape)) {
                self.state.landscape_top_bar = self.state.landscape_top_bar.toggle();
                self.sync_settings_ui(cx);
                self.ui.redraw(cx);
            } else if self.tapped(cx, event, ids!(row_toggle_motion)) {
                self.state.motion_mode = self.state.motion_mode.toggle();
                let reduce = self.state.motion_mode.is_reduce();
                if let Some(mut ts) = self
                    .ui
                    .widget(cx, ids!(settings_turnstile))
                    .borrow_mut::<TurnstileView>()
                {
                    ts.set_reduce_motion(reduce);
                }
                self.sync_settings_ui(cx);
                self.ui.redraw(cx);
            }
            return;
        }

        // Bottom 4-tab bar.
        if self.tapped(cx, event, ids!(tab_discover)) {
            self.switch_root_page(cx, AppPage::Discover);
        } else if self.tapped(cx, event, ids!(tab_dynamic)) {
            self.switch_root_page(cx, AppPage::Dynamic);
        } else if self.tapped(cx, event, ids!(tab_library)) {
            self.switch_root_page(cx, AppPage::Library);
        } else if self.tapped(cx, event, ids!(tab_profile)) {
            self.switch_root_page(cx, AppPage::Profile);
        }

        match self.state.active_page {
            AppPage::Discover => {
                if self.tapped(cx, event, ids!(pivot_recommend)) {
                    self.switch_channel(cx, DiscoverChannel::Recommend);
                } else if self.tapped(cx, event, ids!(pivot_popular)) {
                    self.switch_channel(cx, DiscoverChannel::Popular);
                } else if self.tapped(cx, event, ids!(pivot_partition)) {
                    self.switch_channel(cx, DiscoverChannel::Partition);
                } else if self.tapped(cx, event, ids!(pivot_live)) {
                    self.switch_channel(cx, DiscoverChannel::Live);
                } else if self.tapped(cx, event, ids!(story_btn)) {
                    self.state.story_banner_visible = !self.state.story_banner_visible;
                    self.sync_story_banner(cx);
                    self.ui.redraw(cx);
                } else if self.state.story_banner_visible
                    && self.tapped(cx, event, ids!(story_close_btn))
                {
                    self.state.story_banner_visible = false;
                    self.sync_story_banner(cx);
                    self.ui.redraw(cx);
                } else if !self.state.mini_audio_active
                    && self.tapped(cx, event, ids!(search_settings_btn))
                {
                    self.open_settings(cx);
                } else if self.tapped(cx, event, ids!(search_input_pill)) {
                    self.state.toast_message = Some("完整搜索将在 Slice 2 开放".to_string());
                    self.sync_toast_banner(cx);
                    self.ui.redraw(cx);
                } else if self.state.toast_message.is_some()
                    && self.tapped(cx, event, ids!(toast_banner))
                {
                    self.state.toast_message = None;
                    self.sync_toast_banner(cx);
                    self.ui.redraw(cx);
                }
            }
            AppPage::Dynamic => {
                if self.tapped(cx, event, ids!(dynamic_back_discover_btn)) {
                    self.switch_root_page(cx, AppPage::Discover);
                }
            }
            AppPage::Library => {
                if self.tapped(cx, event, ids!(seg_history)) {
                    self.switch_library_segment(cx, LibrarySegment::History);
                } else if self.tapped(cx, event, ids!(seg_bangumi)) {
                    self.switch_library_segment(cx, LibrarySegment::Bangumi);
                } else if self.tapped(cx, event, ids!(seg_favorites)) {
                    self.switch_library_segment(cx, LibrarySegment::Favorites);
                } else if self.tapped(cx, event, ids!(seg_offline)) {
                    self.switch_library_segment(cx, LibrarySegment::Offline);
                }
            }
            AppPage::Profile => {
                if self.tapped(cx, event, ids!(profile_settings_row)) {
                    self.open_settings(cx);
                }
            }
            AppPage::Settings => {}
        }
    }

    pub fn drain_intents(&mut self, cx: &mut Cx) {
        if self.state.pending_intents.is_empty() {
            return;
        }
        let intents: Vec<UiIntent> = self.state.pending_intents.drain(..).collect();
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
                UiIntent::SwipeChannelDelta(dx) => {
                    let idx = AppState::channel_index(self.state.active_channel);
                    let at_left_edge = idx == 0 && dx > 0.0;
                    let at_right_edge = idx + 1 == CHANNELS.len() && dx < 0.0;
                    if at_left_edge || at_right_edge {
                        // Damped elastic overscroll resistance at first/last channel (Decision 9A).
                        let sign = dx.signum();
                        let damped = sign * (dx.abs().powf(0.68) * 2.2).min(30.0);
                        self.state.pivot_bounce_offset = damped;
                        self.state.pivot_bounce_target = damped;
                        let mut pivot_row = self.ui.view(cx, ids!(pivot_scroll_row));
                        script_apply_eval!(cx, pivot_row, {
                            use mod.prelude.widgets.*
                            margin: Inset { left: #(damped) top: 0 right: 0 bottom: 0 }
                        });
                        self.ui.redraw(cx);
                    }
                }
                UiIntent::SwipeChannelCommit(dx) => {
                    let idx = AppState::channel_index(self.state.active_channel);
                    if dx <= -56.0 && idx + 1 < CHANNELS.len() {
                        self.switch_channel(cx, CHANNELS[idx + 1]);
                    } else if dx >= 56.0 && idx > 0 {
                        self.switch_channel(cx, CHANNELS[idx - 1]);
                    }
                    // Snap pivot row cleanly back to 0 with damped settle.
                    if self.state.pivot_bounce_offset.abs() > 0.5 {
                        self.state.pivot_bounce_target = 0.0;
                        self.bounce_next_frame = cx.new_next_frame();
                    }
                }
            }
        }
    }

    pub fn request_channel(&mut self, channel: DiscoverChannel, page: u32, force_refresh: bool) {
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
            bridge.send(CoreCommand::LoadChannel {
                channel,
                page,
                force_refresh,
            });
        }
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

    fn switch_root_page(&mut self, cx: &mut Cx, page: AppPage) {
        self.state.last_root_page = page;
        self.state.active_page = page;
        self.state.story_banner_visible = false;
        self.sync_navigation(cx);
        self.ui.redraw(cx);
    }

    fn switch_channel(&mut self, cx: &mut Cx, channel: DiscoverChannel) {
        if self.state.active_channel == channel {
            return;
        }
        self.state.active_channel = channel;
        if !self.state.feed(channel).requested_once {
            self.request_channel(channel, 1, false);
        }
        self.sync_pivot_bar(cx);
        self.ui.redraw(cx);
    }

    fn switch_library_segment(&mut self, cx: &mut Cx, seg: LibrarySegment) {
        self.state.library_segment = seg;
        self.sync_library_segments(cx);
        self.ui.redraw(cx);
    }

    fn open_settings(&mut self, cx: &mut Cx) {
        if self.state.active_page != AppPage::Settings {
            self.state.last_root_page = self.state.active_page;
        }
        self.state.active_page = AppPage::Settings;
        self.sync_settings_ui(cx);
        let reduce = self.state.motion_mode.is_reduce();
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

    pub fn close_settings(&mut self, cx: &mut Cx) {
        self.state.active_page = self.state.last_root_page;
        self.sync_navigation(cx);
        let reduce = self.state.motion_mode.is_reduce();
        if let Some(mut ts) = self
            .ui
            .widget(cx, ids!(settings_turnstile))
            .borrow_mut::<TurnstileView>()
        {
            ts.set_reduce_motion(reduce);
            ts.start_exit(cx);
        }
        self.ui.redraw(cx);
    }

    fn apply_safe_areas(&mut self, cx: &mut Cx) {
        let top = self.state.safe_top;
        let bottom = self.state.safe_bottom;
        let mut safe_top = self.ui.view(cx, ids!(safe_top_spacer));
        let mut safe_bottom = self.ui.view(cx, ids!(safe_bottom_spacer));
        let mut settings_safe_top = self.ui.view(cx, ids!(settings_safe_top));
        let mut settings_safe_bottom = self.ui.view(cx, ids!(settings_safe_bottom));
        script_apply_eval!(cx, safe_top, { height: #(top) });
        script_apply_eval!(cx, safe_bottom, { height: #(bottom) });
        script_apply_eval!(cx, settings_safe_top, { height: #(top) });
        script_apply_eval!(cx, settings_safe_bottom, { height: #(bottom) });
    }

    fn sync_navigation(&mut self, cx: &mut Cx) {
        let shown_root = if self.state.active_page == AppPage::Settings {
            self.state.last_root_page
        } else {
            self.state.active_page
        };

        self.ui
            .view(cx, ids!(page_discover))
            .set_visible(cx, shown_root == AppPage::Discover);
        self.ui
            .view(cx, ids!(page_dynamic))
            .set_visible(cx, shown_root == AppPage::Dynamic);
        self.ui
            .view(cx, ids!(page_library))
            .set_visible(cx, shown_root == AppPage::Library);
        self.ui
            .view(cx, ids!(page_profile))
            .set_visible(cx, shown_root == AppPage::Profile);

        // Inverted search bar lives on Discover tab ONLY, above the Bottom Bar.
        self.ui
            .view(cx, ids!(search_bar_container))
            .set_visible(cx, shown_root == AppPage::Discover);
        self.ui
            .view(cx, ids!(search_settings_btn))
            .set_visible(cx, !self.state.mini_audio_active);

        self.sync_story_banner(cx);
        self.sync_toast_banner(cx);
        self.sync_bottom_tabs(cx, shown_root);
    }

    fn sync_story_banner(&mut self, cx: &mut Cx) {
        let show =
            self.state.active_page == AppPage::Discover && self.state.story_banner_visible;
        self.ui
            .view(cx, ids!(story_banner))
            .set_visible(cx, show);
    }

    fn sync_toast_banner(&mut self, cx: &mut Cx) {
        if let Some(msg) = &self.state.toast_message {
            self.ui.label(cx, ids!(toast_label)).set_text(cx, msg);
            self.ui.view(cx, ids!(toast_banner)).set_visible(cx, true);
        } else {
            self.ui.view(cx, ids!(toast_banner)).set_visible(cx, false);
        }
    }

    fn sync_bottom_tabs(&mut self, cx: &mut Cx, active: AppPage) {
        let pal = self.state.theme.palette();
        let is_dark = self.state.theme.is_dark();

        let tabs: [(&[LiveId], &[LiveId], &[LiveId], &[LiveId], &[LiveId], &[LiveId], bool); 4] = [
            (
                ids!(tab_discover_label),
                ids!(tab_discover_on_dark),
                ids!(tab_discover_off_dark),
                ids!(tab_discover_on_light),
                ids!(tab_discover_off_light),
                ids!(tab_discover),
                active == AppPage::Discover,
            ),
            (
                ids!(tab_dynamic_label),
                ids!(tab_dynamic_on_dark),
                ids!(tab_dynamic_off_dark),
                ids!(tab_dynamic_on_light),
                ids!(tab_dynamic_off_light),
                ids!(tab_dynamic),
                active == AppPage::Dynamic,
            ),
            (
                ids!(tab_library_label),
                ids!(tab_library_on_dark),
                ids!(tab_library_off_dark),
                ids!(tab_library_on_light),
                ids!(tab_library_off_light),
                ids!(tab_library),
                active == AppPage::Library,
            ),
            (
                ids!(tab_profile_label),
                ids!(tab_profile_on_dark),
                ids!(tab_profile_off_dark),
                ids!(tab_profile_on_light),
                ids!(tab_profile_off_light),
                ids!(tab_profile),
                active == AppPage::Profile,
            ),
        ];

        for (lbl_id, on_d, off_d, on_l, off_l, _root_id, is_on) in tabs {
            let color = if is_on {
                pal.primary
            } else {
                pal.on_surface_variant
            };
            let mut lbl = self.ui.label(cx, lbl_id);
            script_apply_eval!(cx, lbl, { draw_text +: { color: #(color) } });
            self.ui.view(cx, on_d).set_visible(cx, is_dark && is_on);
            self.ui.view(cx, off_d).set_visible(cx, is_dark && !is_on);
            self.ui.view(cx, on_l).set_visible(cx, !is_dark && is_on);
            self.ui.view(cx, off_l).set_visible(cx, !is_dark && !is_on);
        }
    }

    fn sync_pivot_bar(&mut self, cx: &mut Cx) {
        let pal = self.state.theme.palette();
        let active = self.state.active_channel;

        let items = [
            (
                DiscoverChannel::Recommend,
                ids!(pivot_recommend_label),
                ids!(pivot_recommend_bar),
            ),
            (
                DiscoverChannel::Popular,
                ids!(pivot_popular_label),
                ids!(pivot_popular_bar),
            ),
            (
                DiscoverChannel::Partition,
                ids!(pivot_partition_label),
                ids!(pivot_partition_bar),
            ),
            (
                DiscoverChannel::Live,
                ids!(pivot_live_label),
                ids!(pivot_live_bar),
            ),
        ];

        for (ch, lbl_id, bar_id) in items {
            let is_on = ch == active;
            let color = if is_on {
                pal.on_surface
            } else {
                pal.on_surface_variant
            };
            let size: f64 = if is_on { 18.0 } else { 15.0 };
            let bar_color = if is_on {
                pal.primary
            } else {
                Vec4f {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                }
            };
            let mut lbl = self.ui.label(cx, lbl_id);
            script_apply_eval!(cx, lbl, {
                draw_text +: {
                    color: #(color)
                    text_style +: { font_size: #(size) }
                }
            });
            let mut bar = self.ui.view(cx, bar_id);
            script_apply_eval!(cx, bar, {
                draw_bg +: { color: #(bar_color) }
            });
        }

        // Clipped peek hint on the right edge (no ellipsis).
        let mut peek_lbl = self.ui.label(cx, ids!(pivot_peek_label));
        script_apply_eval!(cx, peek_lbl, {
            draw_text +: { color: #(pal.outline) }
        });
    }

    fn sync_library_segments(&mut self, cx: &mut Cx) {
        let pal = self.state.theme.palette();
        let active = self.state.library_segment;

        let segs = [
            (LibrarySegment::History, ids!(seg_history), ids!(seg_history_label)),
            (LibrarySegment::Bangumi, ids!(seg_bangumi), ids!(seg_bangumi_label)),
            (
                LibrarySegment::Favorites,
                ids!(seg_favorites),
                ids!(seg_favorites_label),
            ),
            (LibrarySegment::Offline, ids!(seg_offline), ids!(seg_offline_label)),
        ];

        for (seg, pill_id, lbl_id) in segs {
            let is_on = seg == active;
            let bg = if is_on {
                pal.surface_container_highest
            } else {
                pal.surface_container
            };
            let border = if is_on {
                pal.primary
            } else {
                pal.outline_variant
            };
            let text_color = if is_on {
                pal.on_surface
            } else {
                pal.on_surface_variant
            };
            let mut pill = self.ui.view(cx, pill_id);
            script_apply_eval!(cx, pill, {
                draw_bg +: { color: #(bg) border_color: #(border) }
            });
            let mut lbl = self.ui.label(cx, lbl_id);
            script_apply_eval!(cx, lbl, {
                draw_text +: { color: #(text_color) }
            });
        }

        self.ui
            .label(cx, ids!(library_empty_title))
            .set_text(cx, active.empty_heading());
        self.ui
            .label(cx, ids!(library_empty_hint))
            .set_text(cx, active.empty_hint());
    }

    fn sync_settings_ui(&mut self, cx: &mut Cx) {
        self.ui
            .label(cx, ids!(theme_value_label))
            .set_text(cx, self.state.theme.display_label());
        self.ui
            .label(cx, ids!(landscape_value_label))
            .set_text(cx, self.state.landscape_top_bar.display_label());
        self.ui
            .label(cx, ids!(motion_value_label))
            .set_text(cx, self.state.motion_mode.display_label());
    }

    fn apply_theme(&mut self, cx: &mut Cx) {
        let pal = self.state.theme.palette();
        let is_dark = self.state.theme.is_dark();

        // Surface backgrounds.
        for id in [
            ids!(root_shell),
            ids!(safe_top_spacer),
            ids!(safe_bottom_spacer),
            ids!(pivot_bar),
            ids!(story_btn_wrap),
            ids!(page_discover),
            ids!(page_dynamic),
            ids!(page_library),
            ids!(page_profile),
            ids!(dynamic_top_bar),
            ids!(library_top_bar),
            ids!(profile_top_bar),
            ids!(bottom_nav_bar),
            ids!(search_bar_container),
            ids!(settings_surface),
            ids!(settings_safe_top),
            ids!(settings_safe_bottom),
            ids!(settings_top_bar),
        ] {
            let mut v = self.ui.view(cx, id);
            script_apply_eval!(cx, v, { draw_bg +: { color: #(pal.surface) } });
        }

        // Hairline 1px outline_variant dividers.
        for id in [
            ids!(dynamic_divider),
            ids!(library_divider),
            ids!(profile_divider),
            ids!(bottom_nav_divider),
            ids!(settings_divider),
        ] {
            let mut v = self.ui.view(cx, id);
            script_apply_eval!(cx, v, { draw_bg +: { color: #(pal.outline_variant) } });
        }

        // Container cards & bordered pills.
        for id in [
            ids!(search_input_pill),
            ids!(story_btn),
            ids!(story_banner_card),
            ids!(dynamic_empty_card),
            ids!(library_empty_card),
            ids!(profile_header_card),
            ids!(profile_settings_row),
            ids!(profile_zig_row),
            ids!(row_toggle_theme),
            ids!(row_toggle_landscape),
            ids!(row_toggle_motion),
            ids!(settings_about_card),
            ids!(toast_card),
        ] {
            let mut v = self.ui.view(cx, id);
            script_apply_eval!(cx, v, {
                draw_bg +: {
                    color: #(pal.surface_container)
                    border_color: #(pal.outline_variant)
                }
            });
        }

        let mut avatar = self.ui.view(cx, ids!(profile_avatar));
        script_apply_eval!(cx, avatar, {
            draw_bg +: {
                color: #(pal.surface_container_highest)
                border_color: #(pal.outline_variant)
            }
        });

        let mut story_close = self.ui.view(cx, ids!(story_close_btn));
        script_apply_eval!(cx, story_close, {
            draw_bg +: {
                color: #(pal.surface_container_high)
                border_color: #(pal.outline_variant)
            }
        });

        let mut dyn_cta = self.ui.view(cx, ids!(dynamic_back_discover_btn));
        script_apply_eval!(cx, dyn_cta, {
            draw_bg +: { color: #(pal.primary) }
        });
        let mut dyn_cta_lbl = self.ui.label(cx, ids!(dynamic_back_discover_label));
        script_apply_eval!(cx, dyn_cta_lbl, {
            draw_text +: { color: #(pal.on_primary) }
        });

        // Primary foreground titles/labels.
        for id in [
            ids!(story_btn_label),
            ids!(story_banner_title),
            ids!(story_close_label),
            ids!(dynamic_title),
            ids!(dynamic_empty_title),
            ids!(library_title),
            ids!(library_empty_title),
            ids!(profile_title),
            ids!(profile_guest_name),
            ids!(profile_settings_label),
            ids!(profile_zig_label),
            ids!(settings_title),
            ids!(theme_row_title),
            ids!(landscape_row_title),
            ids!(motion_row_title),
            ids!(about_card_title),
            ids!(about_name_value),
            ids!(about_id_value),
            ids!(about_repo_value),
            ids!(toast_label),
        ] {
            let mut l = self.ui.label(cx, id);
            script_apply_eval!(cx, l, { draw_text +: { color: #(pal.on_surface) } });
        }

        // Secondary muted labels.
        for id in [
            ids!(search_placeholder),
            ids!(story_banner_hint),
            ids!(dynamic_empty_hint),
            ids!(library_empty_hint),
            ids!(profile_guest_hint),
            ids!(profile_settings_hint),
            ids!(settings_group_display),
            ids!(settings_group_player),
            ids!(settings_group_about),
            ids!(about_name_key),
            ids!(about_id_key),
            ids!(about_repo_key),
            ids!(about_license_note),
        ] {
            let mut l = self.ui.label(cx, id);
            script_apply_eval!(cx, l, {
                draw_text +: { color: #(pal.on_surface_variant) }
            });
        }

        for id in [
            ids!(theme_value_label),
            ids!(landscape_value_label),
            ids!(motion_value_label),
            ids!(profile_zig_status),
        ] {
            let mut l = self.ui.label(cx, id);
            let col = if id == ids!(profile_zig_status) && !self.state.zig_ok {
                pal.error
            } else {
                pal.primary
            };
            script_apply_eval!(cx, l, { draw_text +: { color: #(col) } });
        }

        // Theme-matched icon visibility.
        self.ui.view(cx, ids!(search_icon_dark)).set_visible(cx, is_dark);
        self.ui.view(cx, ids!(search_icon_light)).set_visible(cx, !is_dark);
        self.ui.view(cx, ids!(search_gear_dark)).set_visible(cx, is_dark);
        self.ui.view(cx, ids!(search_gear_light)).set_visible(cx, !is_dark);
        self.ui.view(cx, ids!(settings_back_dark)).set_visible(cx, is_dark);
        self.ui.view(cx, ids!(settings_back_light)).set_visible(cx, !is_dark);
        self.ui.view(cx, ids!(profile_chev_dark)).set_visible(cx, is_dark);
        self.ui.view(cx, ids!(profile_chev_light)).set_visible(cx, !is_dark);

        let shown_root = if self.state.active_page == AppPage::Settings {
            self.state.last_root_page
        } else {
            self.state.active_page
        };
        self.sync_bottom_tabs(cx, shown_root);
        self.sync_pivot_bar(cx);
        self.sync_library_segments(cx);
    }
}
