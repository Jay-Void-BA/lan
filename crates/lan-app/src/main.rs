// 「岚」（Lan）Makepad 2.0 mobile client entrypoint — Metro UI v3 (OLED Pure Black).
// No src/lib.rs: app_main! lives directly in src/main.rs for Android JNI_OnLoad and iOS UIApplicationMain.
// SPDX-License-Identifier: GPL-3.0-only

pub use makepad_widgets;
use makepad_widgets::*;

mod app;
mod bridge;
mod qr_widget;
mod state;
mod theme;
mod turnstile;
mod widgets;

use crate::bridge::CoreBridge;
use crate::state::AppState;

app_main!(App, font_set: System);

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    startup() do #(App::script_component(vm)) {
        ui: Root {
            main_window := Window {
                show_caption_bar: false
                window.inner_size: vec2(390, 844)
                pass.clear_color: #x000000

                body +: {
                    flow: Overlay
                    width: Fill
                    height: Fill

                    // ==================== LAYER 1: MAIN PIVOT SHELL (COLD-LAUNCH STAGGER) ====================
                    root_launch_turnstile := mod.widgets.TurnstileView {
                        visible: true

                        root_shell := SolidView {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x000000

                            main_column := View {
                                width: Fill
                                height: Fill
                                flow: Down

                                safe_top_spacer := SolidView {
                                    width: Fill
                                    height: 0
                                    show_bg: true
                                    draw_bg.color: #x000000
                                }

                                // Giant Source Han Sans ExtraLight/Light Main Pivot Header (NO Bottom Tab Bar!).
                                pivot_header := View {
                                    width: Fill
                                    height: 66
                                    clip_x: true
                                    clip_y: false
                                    flow: Right
                                    align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }

                                    pivot_header_track := View {
                                        width: Fit
                                        height: Fit
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        margin: Inset { left: 16 right: 0 top: 0 bottom: 0 }
                                        spacing: 24

                                        pivot_discover := SolidView {
                                            width: 102 height: Fit
                                            padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                            align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000

                                            pivot_discover_on_wrap := View {
                                                width: Fit height: Fit
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 38.0 } }
                                                    text: "发现"
                                                }
                                            }
                                            pivot_discover_off_wrap := View {
                                                width: Fit height: Fit visible: false
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x474B52 text_style: mod.themes.lan_font_extralight { font_size: 38.0 } }
                                                    text: "发现"
                                                }
                                            }
                                        }

                                        pivot_dynamic := SolidView {
                                            width: 102 height: Fit
                                            padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                            align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000

                                            pivot_dynamic_on_wrap := View {
                                                width: Fit height: Fit visible: false
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 38.0 } }
                                                    text: "动态"
                                                }
                                            }
                                            pivot_dynamic_off_wrap := View {
                                                width: Fit height: Fit
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x474B52 text_style: mod.themes.lan_font_extralight { font_size: 38.0 } }
                                                    text: "动态"
                                                }
                                            }
                                        }

                                        pivot_library := SolidView {
                                            width: 102 height: Fit
                                            padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                            align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000

                                            pivot_library_on_wrap := View {
                                                width: Fit height: Fit visible: false
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 38.0 } }
                                                    text: "片库"
                                                }
                                            }
                                            pivot_library_off_wrap := View {
                                                width: Fit height: Fit
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x474B52 text_style: mod.themes.lan_font_extralight { font_size: 38.0 } }
                                                    text: "片库"
                                                }
                                            }
                                        }

                                        pivot_profile := SolidView {
                                            width: 102 height: Fit
                                            padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                            align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000

                                            pivot_profile_on_wrap := View {
                                                width: Fit height: Fit visible: false
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 38.0 } }
                                                    text: "我的"
                                                }
                                            }
                                            pivot_profile_off_wrap := View {
                                                width: Fit height: Fit
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x474B52 text_style: mod.themes.lan_font_extralight { font_size: 38.0 } }
                                                    text: "我的"
                                                }
                                            }
                                        }
                                    }
                                }

                                // Discover sub-channel strip (visible ONLY on Discover; NO Story tap button!).
                                subchannel_bar := View {
                                    width: Fill
                                    height: 36
                                    flow: Right
                                    align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 16 right: 16 top: 2 bottom: 0 }
                                    spacing: 22

                                    sub_recommend := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000

                                        sub_recommend_on_wrap := View {
                                            width: Fit height: Fit
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "推荐"
                                            }
                                        }
                                        sub_recommend_off_wrap := View {
                                            width: Fit height: Fit visible: false
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "推荐"
                                            }
                                        }
                                        View {
                                            width: 28 height: 2.5
                                            sub_recommend_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                        }
                                    }

                                    sub_popular := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000

                                        sub_popular_on_wrap := View {
                                            width: Fit height: Fit visible: false
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "热门"
                                            }
                                        }
                                        sub_popular_off_wrap := View {
                                            width: Fit height: Fit
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "热门"
                                            }
                                        }
                                        View {
                                            width: 28 height: 2.5
                                            sub_popular_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                        }
                                    }

                                    sub_partition := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000

                                        sub_partition_on_wrap := View {
                                            width: Fit height: Fit visible: false
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "分区"
                                            }
                                        }
                                        sub_partition_off_wrap := View {
                                            width: Fit height: Fit
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "分区"
                                            }
                                        }
                                        View {
                                            width: 28 height: 2.5
                                            sub_partition_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                        }
                                    }

                                    sub_live := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000

                                        sub_live_on_wrap := View {
                                            width: Fit height: Fit visible: false
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "直播"
                                            }
                                        }
                                        sub_live_off_wrap := View {
                                            width: Fit height: Fit
                                            Label {
                                                width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                text: "直播"
                                            }
                                        }
                                        View {
                                            width: 28 height: 2.5
                                            sub_live_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                        }
                                    }
                                }

                                // Page content stack (OLED pure black, zero rounded card boxes).
                                content_stack := View {
                                    width: Fill
                                    height: Fill
                                    flow: Overlay

                                    // ---------------- DISCOVER ----------------
                                    page_discover := View {
                                        width: Fill
                                        height: Fill
                                        flow: Overlay

                                        feed_slide_wrap := View {
                                            width: Fill
                                            height: Fill
                                            feed_list := mod.widgets.FeedList {}
                                        }

                                        // Subtle left-edge pull cue hinting right-swipe opens Story.
                                        View {
                                            width: Fill
                                            height: Fill
                                            flow: Down
                                            align: Align { x: 0.0 y: 0.5 }
                                            mod.widgets.StoryEdgeCue {}
                                        }
                                    }

                                    // ---------------- DYNAMIC (Frameless) ----------------
                                    page_dynamic := ScrollYView {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        visible: false

                                        View {
                                            width: Fill
                                            height: Fit
                                            flow: Down
                                            padding: Inset { left: 18 right: 18 top: 56 bottom: 48 }
                                            spacing: 12

                                            Label {
                                                width: Fill
                                                height: Fit
                                                draw_text +: {
                                                    color: #xFFFFFF
                                                    text_style: mod.themes.lan_font_extralight { font_size: 24.0 line_spacing: 1.2 }
                                                }
                                                text: "登录后查看关注 UP 主动态"
                                            }

                                            Label {
                                                width: Fill
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9EA4AE
                                                    text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.5 }
                                                }
                                                text: "单列动态流与关注头像条会在账号登录后自动同步"
                                            }

                                            dynamic_login_btn := SolidView {
                                                width: Fit
                                                height: Fit
                                                margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                padding: Inset { left: 0 right: 12 top: 6 bottom: 6 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x00000000

                                                Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x1BA1E2
                                                        text_style: mod.themes.lan_font_regular { font_size: 14.0 }
                                                    }
                                                    text: "扫码或导入凭据登录"
                                                }
                                            }

                                            dynamic_back_discover_btn := SolidView {
                                                width: Fit
                                                height: Fit
                                                padding: Inset { left: 0 right: 12 top: 4 bottom: 4 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x00000000

                                                Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x7A808A
                                                        text_style: mod.themes.lan_font_regular { font_size: 13.0 }
                                                    }
                                                    text: "返回发现"
                                                }
                                            }
                                        }
                                    }

                                    // ---------------- LIBRARY (Borderless 4-Segment Strip) ----------------
                                    page_library := View {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        visible: false

                                        library_segments := View {
                                            width: Fill
                                            height: 36
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 16 right: 16 top: 2 bottom: 0 }
                                            spacing: 22

                                            seg_history := SolidView {
                                                width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                show_bg: true draw_bg.color: #x00000000

                                                seg_history_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                                    text: "历史"
                                                }
                                                View {
                                                    width: 28 height: 2.5
                                                    seg_history_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            seg_bangumi := SolidView {
                                                width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                show_bg: true draw_bg.color: #x00000000

                                                seg_bangumi_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                    text: "追番"
                                                }
                                                View {
                                                    width: 28 height: 2.5
                                                    seg_bangumi_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            seg_favorites := SolidView {
                                                width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                show_bg: true draw_bg.color: #x00000000

                                                seg_favorites_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                    text: "收藏"
                                                }
                                                View {
                                                    width: 28 height: 2.5
                                                    seg_favorites_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            seg_offline := SolidView {
                                                width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                show_bg: true draw_bg.color: #x00000000

                                                seg_offline_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                                    text: "离线"
                                                }
                                                View {
                                                    width: 28 height: 2.5
                                                    seg_offline_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }
                                        }

                                        ScrollYView {
                                            width: Fill
                                            height: Fill
                                            flow: Down

                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                padding: Inset { left: 18 right: 18 top: 52 bottom: 48 }
                                                spacing: 10

                                                library_empty_title := Label {
                                                    width: Fill
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #xFFFFFF
                                                        text_style: mod.themes.lan_font_extralight { font_size: 24.0 line_spacing: 1.2 }
                                                    }
                                                    text: "暂无观看历史"
                                                }

                                                library_empty_hint := Label {
                                                    width: Fill
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x9EA4AE
                                                        text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.5 }
                                                    }
                                                    text: "播放过的视频会按时间顺序记录在这里"
                                                }

                                                library_login_btn := SolidView {
                                                    width: Fit
                                                    height: Fit
                                                    margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                    padding: Inset { left: 0 right: 12 top: 6 bottom: 6 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x1BA1E2
                                                            text_style: mod.themes.lan_font_regular { font_size: 14.0 }
                                                        }
                                                        text: "登录账号同步"
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // ---------------- PROFILE (Pure WP Frameless Typography — ZERO Gray Boxes!) ----------------
                                    page_profile := ScrollYView {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        visible: false

                                        View {
                                            width: Fill
                                            height: Fit
                                            flow: Down
                                            padding: Inset { left: 18 right: 18 top: 18 bottom: 52 }

                                            // Guest header.
                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Right
                                                align: Align { x: 0.0 y: 0.0 }
                                                spacing: 14
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 34 }

                                                profile_avatar := RoundedView {
                                                    width: 48
                                                    height: 48
                                                    align: Align { x: 0.5 y: 0.5 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x0D0F13
                                                    draw_bg.border_radius: 4.0

                                                    mod.widgets.IconGuestGlyph {}
                                                }

                                                View {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down

                                                    profile_name := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xFFFFFF
                                                            text_style: mod.themes.lan_font_extralight { font_size: 24.0 line_spacing: 1.15 }
                                                        }
                                                        text: "未登录"
                                                    }

                                                    profile_sub := Label {
                                                        width: Fill
                                                        height: Fit
                                                        margin: Inset { top: 5 left: 0 right: 0 bottom: 0 }
                                                        draw_text +: {
                                                            color: #x8A909B
                                                            text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.4 }
                                                        }
                                                        text: "游客模式，登录后同步收藏与历史"
                                                    }

                                                    profile_login_btn := SolidView {
                                                        width: Fit
                                                        height: Fit
                                                        margin: Inset { top: 10 left: 0 right: 0 bottom: 0 }
                                                        padding: Inset { left: 0 right: 10 top: 2 bottom: 2 }
                                                        show_bg: true
                                                        new_batch: true
                                                        draw_bg.color: #x00000000

                                                        Label {
                                                            width: Fit
                                                            height: Fit
                                                            draw_text +: {
                                                                color: #x1BA1E2
                                                                text_style: mod.themes.lan_font_regular { font_size: 13.5 }
                                                            }
                                                            text: "扫码或导入凭据登录"
                                                        }
                                                    }

                                                    profile_logout_btn := SolidView {
                                                        width: Fit
                                                        height: Fit
                                                        visible: false
                                                        margin: Inset { top: 10 left: 0 right: 0 bottom: 0 }
                                                        padding: Inset { left: 0 right: 10 top: 2 bottom: 2 }
                                                        show_bg: true
                                                        new_batch: true
                                                        draw_bg.color: #x00000000

                                                        Label {
                                                            width: Fit
                                                            height: Fit
                                                            draw_text +: {
                                                                color: #x7A808A
                                                                text_style: mod.themes.lan_font_regular { font_size: 13.0 }
                                                            }
                                                            text: "退出当前账号"
                                                        }
                                                    }
                                                }
                                            }

                                            // Frameless WP Menu Items (22sp Light + 12sp subtitle, 22dp spacing).
                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                spacing: 22

                                                profile_settings_row := SolidView {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down
                                                    spacing: 4
                                                    padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xFFFFFF
                                                            text_style: mod.themes.lan_font_light { font_size: 22.0 line_spacing: 1.2 }
                                                        }
                                                        text: "设置"
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "动效、横屏顶栏、防误触与关于"
                                                    }
                                                }

                                                profile_accounts_row := SolidView {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down
                                                    spacing: 4
                                                    padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xFFFFFF
                                                            text_style: mod.themes.lan_font_light { font_size: 22.0 line_spacing: 1.2 }
                                                        }
                                                        text: "多账号与用途路由"
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "主账号  推荐  历史  独立取流"
                                                    }
                                                }

                                                profile_zig_row := SolidView {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down
                                                    spacing: 4
                                                    padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xFFFFFF
                                                            text_style: mod.themes.lan_font_light { font_size: 22.0 line_spacing: 1.2 }
                                                        }
                                                        text: "底层引擎状态"
                                                    }
                                                    profile_zig_status := Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x1BA1E2
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "底层引擎初始化中"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Bottom Borderless Line-Only Search Dock (Discover ONLY — NO Bottom Tab Bar!).
                            search_dock_align := View {
                                width: Fill
                                height: Fill
                                flow: Down
                                align: Align { x: 0.0 y: 1.0 }

                                search_dock := View {
                                    width: Fill
                                    height: Fit
                                    flow: Overlay

                                    mod.widgets.SearchDockScrim {
                                        width: Fill
                                        height: 112
                                    }

                                    search_dock_inner := View {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        align: Align { x: 0.0 y: 1.0 }
                                        padding: Inset { left: 16 right: 16 top: 28 bottom: 0 }

                                        search_line_row := View {
                                            width: Fill
                                            height: 44
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            spacing: 8

                                            search_trigger := SolidView {
                                                width: Fill
                                                height: 44
                                                flow: Right
                                                align: Align { x: 0.0 y: 0.5 }
                                                spacing: 10
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x00000000

                                                mod.widgets.IconSearch {}

                                                Label {
                                                    width: Fill
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x707680
                                                        text_style: mod.themes.lan_font_light { font_size: 14.0 }
                                                    }
                                                    text: "搜索视频、番剧或 UP 主"
                                                }
                                            }

                                            search_settings_btn := SolidView {
                                                width: 44
                                                height: 44
                                                align: Align { x: 0.5 y: 0.5 }
                                                margin: Inset { left: 0 right: -10 top: 0 bottom: 0 }
                                                show_bg: true
                                                draw_bg.color: #x00000000

                                                mod.widgets.IconSettings {}
                                            }
                                        }

                                        // Single razor-sharp hairline (swaps static bars via visibility, never color mutation).
                                        View {
                                            width: Fill
                                            height: 1.5
                                            flow: Overlay

                                            search_hairline_idle := SolidView {
                                                width: Fill
                                                height: 1
                                                show_bg: true
                                                draw_bg.color: #x575D68
                                            }
                                            search_hairline_active := SolidView {
                                                width: Fill
                                                height: 1.5
                                                visible: false
                                                show_bg: true
                                                draw_bg.color: #x1BA1E2
                                            }
                                        }

                                        // 24dp anti-mistouch home-indicator safe buffer.
                                        search_safe_bottom_pad := View {
                                            width: Fill
                                            height: 24
                                        }
                                    }
                                }
                            }

                            // Subtle centered bottom home hairline indicator.
                            home_indicator_layer := View {
                                width: Fill
                                height: Fill
                                flow: Down
                                align: Align { x: 0.5 y: 1.0 }
                                padding: Inset { left: 0 right: 0 top: 0 bottom: 8 }

                                RoundedView {
                                    width: 108
                                    height: 3
                                    show_bg: true
                                    draw_bg.color: #xFFFFFF38
                                    draw_bg.border_radius: 2.0
                                }
                            }
                        }
                    }

                    // ==================== LAYER 1.5: NEGATIVE-1 VERTICAL STORY (ABOVE MAIN SHELL) ====================
                    story_layer := SolidView {
                        width: Fill
                        height: Fill
                        flow: Overlay
                        show_bg: true
                        new_batch: true
                        draw_bg.color: #x000000
                        visible: false

                        story_bg_placeholder := SolidView {
                            width: Fill
                            height: Fill
                            show_bg: true
                            draw_bg.color: #x000000
                        }

                        // Landscape videos render centered on pure OLED #x000000 with zero stretching/blurring.
                        story_main_center := View {
                            width: Fill
                            height: Fill
                            align: Align { x: 0.5 y: 0.5 }

                            story_main_img := Image {
                                width: Fill
                                height: 220
                                fit: ImageFit.Biggest
                                visible: false
                            }
                        }

                        story_portrait_wrap := View {
                            width: Fill
                            height: Fill
                            visible: false

                            story_portrait_img := Image {
                                width: Fill
                                height: Fill
                                fit: ImageFit.Biggest
                            }
                        }

                        // Top gradient scrim + minimal return control.
                        story_top_overlay := View {
                            width: Fill
                            height: Fit
                            flow: Overlay

                            mod.widgets.TopScrim {
                                width: Fill
                                height: 100
                            }

                            story_top_row := View {
                                width: Fill
                                height: Fit
                                flow: Down

                                story_safe_top := View { width: Fill height: 0 }

                                View {
                                    width: Fill
                                    height: 44
                                    flow: Right
                                    align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 10 right: 14 top: 0 bottom: 0 }

                                    story_back_btn := SolidView {
                                        width: Fit
                                        height: 36
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        spacing: 2
                                        padding: Inset { left: 4 right: 8 top: 0 bottom: 0 }
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x00000000

                                        mod.widgets.IconBack {}

                                        Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xFFFFFFCC
                                                text_style: mod.themes.lan_font_regular { font_size: 12.5 }
                                            }
                                            text: "发现"
                                        }
                                    }

                                    View { width: Fill height: 1 }

                                    story_tag_label := Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { right: 10 left: 0 top: 0 bottom: 0 }
                                        draw_text +: {
                                            color: #x38BDF8
                                            text_style: mod.themes.lan_font_medium { font_size: 11.5 }
                                        }
                                        text: "竖屏"
                                    }

                                    story_index_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #xFFFFFFCC
                                            text_style: mod.themes.lan_font_regular { font_size: 11.5 }
                                        }
                                        text: "1 / 1"
                                    }
                                }
                            }
                        }

                        // Right-side minimal 1.5px SVG action column.
                        story_actions_align := View {
                            width: Fill
                            height: Fill
                            flow: Down
                            align: Align { x: 1.0 y: 1.0 }
                            padding: Inset { left: 0 right: 10 top: 0 bottom: 112 }

                            story_actions_col := View {
                                width: Fit
                                height: Fit
                                flow: Down
                                align: Align { x: 0.5 y: 0.5 }
                                spacing: 18

                                story_act_like := SolidView {
                                    width: 44 height: Fit
                                    flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 4
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    story_like_off := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                    story_like_on := View { width: Fit height: Fit visible: false mod.widgets.IconHeartActive {} }
                                    story_like_label := Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                        text: "赞"
                                    }
                                }

                                story_act_coin := SolidView {
                                    width: 44 height: Fit
                                    flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 4
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    mod.widgets.IconCoin {}
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                        text: "投币"
                                    }
                                }

                                story_act_fav := SolidView {
                                    width: 44 height: Fit
                                    flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 4
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    story_fav_off := View { width: Fit height: Fit mod.widgets.IconStar {} }
                                    story_fav_on := View { width: Fit height: Fit visible: false mod.widgets.IconStarActive {} }
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                        text: "收藏"
                                    }
                                }

                                story_act_comment := SolidView {
                                    width: 44 height: Fit
                                    flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 4
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    mod.widgets.IconComment {}
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                        text: "评论"
                                    }
                                }

                                story_act_share := SolidView {
                                    width: 44 height: Fit
                                    flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 4
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    mod.widgets.IconShare {}
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                        text: "分享"
                                    }
                                }
                            }
                        }

                        // Bottom gradient scrim + UP & title + 2dp cyan progress hairline.
                        story_bottom_align := View {
                            width: Fill
                            height: Fill
                            flow: Down
                            align: Align { x: 0.0 y: 1.0 }

                            story_bottom_box := View {
                                width: Fill
                                height: Fit
                                flow: Overlay

                                mod.widgets.DeepBottomScrim {
                                    width: Fill
                                    height: 150
                                }

                                story_bottom_text := View {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    align: Align { x: 0.0 y: 1.0 }
                                    padding: Inset { left: 18 right: 68 top: 38 bottom: 26 }
                                    spacing: 6

                                    story_up_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #x38BDF8
                                            text_style: mod.themes.lan_font_medium { font_size: 13.0 }
                                        }
                                        text: "@岚客户端"
                                    }

                                    story_title_label := Label {
                                        width: Fill
                                        height: Fit
                                        draw_text +: {
                                            color: #xFFFFFF
                                            text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.4 }
                                        }
                                        text: "正在载入竖屏推荐"
                                    }

                                    Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { top: 2 left: 0 right: 0 bottom: 0 }
                                        draw_text +: {
                                            color: #xFFFFFF7A
                                            text_style: mod.themes.lan_font_regular { font_size: 10.5 }
                                        }
                                        text: "向左滑动返回发现   点击右侧互动打开详情"
                                    }
                                }
                            }

                            story_progress_track := SolidView {
                                width: Fill
                                height: 2
                                flow: Right
                                show_bg: true
                                draw_bg.color: #xFFFFFF28

                                story_progress_fill := SolidView {
                                    width: 130
                                    height: 2
                                    show_bg: true
                                    draw_bg.color: #x1BA1E2
                                }
                            }
                        }
                    }

                    // ==================== LAYER 2: SETTINGS (3D TURNSTILE) ====================
                    settings_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        settings_surface := SolidView {
                            width: Fill
                            height: Fill
                            flow: Down
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x000000

                            settings_safe_top := View { width: Fill height: 0 }

                            settings_top_bar := View {
                                width: Fill
                                height: 52
                                flow: Right
                                align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 }
                                spacing: 4

                                settings_back_btn := SolidView {
                                    width: 44
                                    height: 44
                                    align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true
                                    draw_bg.color: #x00000000

                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fit
                                    height: Fit
                                    draw_text +: {
                                        color: #xFFFFFF
                                        text_style: mod.themes.lan_font_extralight { font_size: 32.0 line_spacing: 1.05 }
                                    }
                                    text: "设置"
                                }
                            }

                            ScrollYView {
                                width: Fill
                                height: Fill
                                flow: Down

                                View {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    padding: Inset { left: 20 right: 20 top: 8 bottom: 32 }

                                    // Group 1: 动效与手感
                                    Label {
                                        width: Fit height: Fit
                                        margin: Inset { bottom: 6 left: 0 right: 0 top: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                        text: "动效与手感"
                                    }

                                    row_toggle_turnstile := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 0 right: 0 top: 7 bottom: 7 }
                                        spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 3
                                            Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.0 line_spacing: 1.25 } }
                                                text: "Metro 3D 翻页动效"
                                            }
                                            Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                text: "设置与播放器启用可打断透视翻页"
                                            }
                                        }
                                        toggle_turnstile := mod.widgets.WpToggle {}
                                    }

                                    row_toggle_search_hide := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 0 right: 0 top: 7 bottom: 7 }
                                        spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 3
                                            Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.0 line_spacing: 1.25 } }
                                                text: "底部搜索栏滚动隐显"
                                            }
                                            Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                text: "下滑收起搜索栏，上滑立即浮出"
                                            }
                                        }
                                        toggle_search_hide := mod.widgets.WpToggle {}
                                    }

                                    // Group 2: 播放器
                                    Label {
                                        width: Fit height: Fit
                                        margin: Inset { top: 16 bottom: 6 left: 0 right: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                        text: "播放器"
                                    }

                                    row_toggle_landscape := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 0 right: 0 top: 7 bottom: 7 }
                                        spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 3
                                            Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.0 line_spacing: 1.25 } }
                                                text: "横屏顶栏外露互动"
                                            }
                                            Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                text: "横屏顶栏直接外露赞、币、藏与享"
                                            }
                                        }
                                        toggle_landscape := mod.widgets.WpToggle {}
                                    }

                                    // Group 3: 系统与防误触
                                    Label {
                                        width: Fit height: Fit
                                        margin: Inset { top: 16 bottom: 6 left: 0 right: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                        text: "系统与防误触"
                                    }

                                    row_toggle_double_back := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 0 right: 0 top: 7 bottom: 7 }
                                        spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 3
                                            Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.0 line_spacing: 1.25 } }
                                                text: "双击返回退出应用"
                                            }
                                            Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                text: "根页面两秒内两次返回退出"
                                            }
                                        }
                                        toggle_double_back := mod.widgets.WpToggle {}
                                    }

                                    // Group 4: 关于 (Frameless Spec Block — ZERO Gray Boxes)
                                    Label {
                                        width: Fit height: Fit
                                        margin: Inset { top: 16 bottom: 6 left: 0 right: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                        text: "关于"
                                    }

                                    View {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        margin: Inset { bottom: 8 left: 0 right: 0 top: 0 }

                                        about_name_value := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 22.0 } }
                                            text: "岚"
                                        }
                                        about_version_value := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                            text: "0.1.0"
                                        }
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down spacing: 2 margin: Inset { bottom: 8 left: 0 right: 0 top: 0 }
                                        Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                            text: "包标识"
                                        }
                                        about_id_value := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } }
                                            text: "io.github.lan.mobile"
                                        }
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down spacing: 2 margin: Inset { bottom: 8 left: 0 right: 0 top: 0 }
                                        Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                            text: "项目地址"
                                        }
                                        about_repo_value := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } }
                                            text: ""
                                        }
                                    }

                                    about_license_note := Label {
                                        width: Fill height: Fit
                                        draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.5 } }
                                        text: ""
                                    }
                                }
                            }

                            settings_safe_bottom := View { width: Fill height: 0 }
                        }
                    }

                    // ==================== LAYER 3: VIDEO PLAYER (3D TURNSTILE) ====================
                    player_turnstile := mod.widgets.TurnstileView {
                        visible: false
                        flow: Overlay

                        player_surface := SolidView {
                            width: Fill
                            height: Fill
                            flow: Down
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x000000

                            // OLED #x000000 safe status-bar strip above the 16:9 stage so L1 controls & danmaku never collide with the notch.
                            player_safe_top := SolidView {
                                width: Fill
                                height: 0
                                show_bg: true
                                draw_bg.color: #x000000
                            }

                            // Full-bleed 16:9 cinema stage.
                            player_stage := SolidView {
                                width: Fill
                                height: 220
                                flow: Overlay
                                clip_x: true
                                clip_y: true
                                show_bg: true
                                new_batch: true
                                draw_bg.color: #x000000

                                player_cover_img := Image {
                                    width: Fill
                                    height: Fill
                                    fit: ImageFit.Biggest
                                    visible: false
                                }

                                // Real Zig-stepped danmaku text overlay layer (safe mid-band y=46..166, outlined 1px dark shadow).
                                player_danmaku_layer := View {
                                    width: Fill
                                    height: Fill
                                    flow: Overlay

                                    dm_slot_0_wrap := View {
                                        width: Fit height: Fit flow: Overlay visible: false
                                        margin: Inset { left: 24 top: 50 right: 0 bottom: 0 }
                                        dm_slot_0_shadow := Label {
                                            width: Fit height: Fit
                                            margin: Inset { left: 1 top: 1 right: 0 bottom: 0 }
                                            draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                        dm_slot_0 := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFFE0 text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                    }
                                    dm_slot_1_wrap := View {
                                        width: Fit height: Fit flow: Overlay visible: false
                                        margin: Inset { left: 120 top: 74 right: 0 bottom: 0 }
                                        dm_slot_1_shadow := Label {
                                            width: Fit height: Fit
                                            margin: Inset { left: 1 top: 1 right: 0 bottom: 0 }
                                            draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                        dm_slot_1 := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFFCC text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                    }
                                    dm_slot_2_wrap := View {
                                        width: Fit height: Fit flow: Overlay visible: false
                                        margin: Inset { left: 48 top: 98 right: 0 bottom: 0 }
                                        dm_slot_2_shadow := Label {
                                            width: Fit height: Fit
                                            margin: Inset { left: 1 top: 1 right: 0 bottom: 0 }
                                            draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                        dm_slot_2 := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x38BDF8DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                    }
                                    dm_slot_3_wrap := View {
                                        width: Fit height: Fit flow: Overlay visible: false
                                        margin: Inset { left: 170 top: 122 right: 0 bottom: 0 }
                                        dm_slot_3_shadow := Label {
                                            width: Fit height: Fit
                                            margin: Inset { left: 1 top: 1 right: 0 bottom: 0 }
                                            draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                        dm_slot_3 := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFFCC text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                    }
                                    dm_slot_4_wrap := View {
                                        width: Fit height: Fit flow: Overlay visible: false
                                        margin: Inset { left: 82 top: 146 right: 0 bottom: 0 }
                                        dm_slot_4_shadow := Label {
                                            width: Fit height: Fit
                                            margin: Inset { left: 1 top: 1 right: 0 bottom: 0 }
                                            draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                        dm_slot_4 := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFFB8 text_style: mod.themes.lan_font_medium { font_size: 13.5 } }
                                            text: ""
                                        }
                                    }
                                }

                                // Temporary 2.0x long-press badge.
                                player_hold_pill_wrap := View {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.5 y: 0.0 }
                                    padding: Inset { left: 0 right: 0 top: 44 bottom: 0 }
                                    visible: false

                                    SolidView {
                                        width: Fit
                                        height: Fit
                                        flow: Down
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x0A0B0DD8

                                        View {
                                            width: Fit height: Fit
                                            padding: Inset { left: 10 right: 10 top: 4 bottom: 4 }
                                            Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 11.5 } }
                                                text: "2.0x 倍速播放中"
                                            }
                                        }
                                        SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                    }
                                }

                                // Minimal OLED stage gesture HUD (brightness / volume / seek preview).
                                player_gesture_hud_wrap := View {
                                    width: Fill
                                    height: Fill
                                    align: Align { x: 0.5 y: 0.5 }
                                    visible: false

                                    SolidView {
                                        width: 204
                                        height: Fit
                                        flow: Down
                                        align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 14 right: 14 top: 10 bottom: 10 }
                                        spacing: 8
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x0A0B0DE0

                                        player_hud_label := Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 12.5 } }
                                            text: "亮度 82%"
                                        }

                                        SolidView {
                                            width: 176
                                            height: 2
                                            flow: Right
                                            show_bg: true
                                            draw_bg.color: #xFFFFFF30

                                            player_hud_fill := SolidView {
                                                width: 126
                                                height: 2
                                                show_bg: true
                                                draw_bg.color: #x1BA1E2
                                            }
                                        }
                                    }
                                }

                                // L1 Top overlay (NO duplicate danmaku toggle on portrait overlay!).
                                player_l1_top_wrap := View {
                                    width: Fill
                                    height: Fit
                                    flow: Overlay

                                    mod.widgets.TopScrim { width: Fill height: 64 }

                                    player_l1_top_col := View {
                                        width: Fill
                                        height: Fit
                                        flow: Down

                                        View {
                                            width: Fill
                                            height: 38
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 2 right: 8 top: 0 bottom: 0 }
                                            spacing: 4

                                            player_back_btn := SolidView {
                                                width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconBack {}
                                            }

                                            player_stage_title := Label {
                                                width: Fill height: Fit
                                                draw_text +: {
                                                    color: #xFFFFFF
                                                    text_style: mod.themes.lan_font_regular { font_size: 12.5 }
                                                }
                                                text: ""
                                            }

                                            player_audio_btn := SolidView {
                                                width: Fit height: 28 padding: Inset { left: 6 right: 6 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000

                                                player_audio_label := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: {
                                                        color: #xFFFFFFE6
                                                        text_style: mod.themes.lan_font_regular { font_size: 11.0 }
                                                    }
                                                    text: "听视频"
                                                }
                                            }

                                            player_more_btn := SolidView {
                                                width: 32 height: 32 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconMore {}
                                            }
                                        }
                                    }
                                }

                                // L1 Bottom overlay + 2dp cyan progress hairline.
                                player_l1_bottom_align := View {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.0 y: 1.0 }

                                    player_l1_bottom_box := View {
                                        width: Fill
                                        height: Fit
                                        flow: Overlay

                                        mod.widgets.DeepBottomScrim { width: Fill height: 64 }

                                        View {
                                            width: Fill
                                            height: Fit
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 6 right: 10 top: 18 bottom: 6 }
                                            spacing: 6

                                            player_play_btn := SolidView {
                                                width: 32 height: 32 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000

                                                player_icon_pause := View { width: Fit height: Fit mod.widgets.IconPauseStage {} }
                                                player_icon_play := View { width: Fit height: Fit visible: false mod.widgets.IconPlayStage {} }
                                            }

                                            player_time_label := Label {
                                                width: Fit height: Fit
                                                draw_text +: {
                                                    color: #xFFFFFFE6
                                                    text_style: mod.themes.lan_font_regular { font_size: 11.0 }
                                                }
                                                text: "00:42 / 03:00"
                                            }

                                            View { width: Fill height: 1 }

                                            player_speed_btn := SolidView {
                                                width: Fit height: 28 padding: Inset { left: 6 right: 6 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000

                                                player_speed_label := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_medium { font_size: 11.0 } }
                                                    text: "1.0x"
                                                }
                                            }

                                            player_quality_btn := SolidView {
                                                width: Fit height: 28 padding: Inset { left: 6 right: 6 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000

                                                player_quality_label := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_medium { font_size: 11.0 } }
                                                    text: "1080P"
                                                }
                                            }

                                            player_fs_btn := SolidView {
                                                width: 32 height: 32 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconFullscreen {}
                                            }
                                        }
                                    }

                                    player_progress_track := SolidView {
                                        width: Fill
                                        height: 2
                                        flow: Right
                                        show_bg: true
                                        draw_bg.color: #xFFFFFF30

                                        player_progress_fill := SolidView {
                                            width: 92
                                            height: 2
                                            show_bg: true
                                            draw_bg.color: #x1BA1E2
                                        }
                                    }
                                }
                            }

                            // 42dp sticky bar (简介 / 评论 left, 弹幕开 + borderless 发弹幕 right).
                            player_sticky_bar := SolidView {
                                width: Fill
                                height: 42
                                flow: Right
                                align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }
                                show_bg: true
                                new_batch: true
                                draw_bg.color: #x000000

                                p_tab_intro := SolidView {
                                    width: Fit height: Fill flow: Down align: Align { x: 0.5 y: 1.0 }
                                    margin: Inset { right: 20 left: 0 top: 0 bottom: 0 }
                                    show_bg: true draw_bg.color: #x00000000

                                    p_tab_intro_label := Label {
                                        width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } margin: Inset { bottom: 6 left: 0 right: 0 top: 0 }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                        text: "简介"
                                    }
                                    View {
                                        width: 28 height: 2.5
                                        p_tab_intro_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                    }
                                }

                                p_tab_comments := SolidView {
                                    width: Fit height: Fill flow: Down align: Align { x: 0.5 y: 1.0 }
                                    show_bg: true draw_bg.color: #x00000000

                                    View {
                                        width: Fit height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 4
                                        margin: Inset { bottom: 6 left: 0 right: 0 top: 0 }

                                        p_tab_comments_label := Label {
                                            width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "评论"
                                        }
                                        p_tab_comments_count := Label {
                                            width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.05 } }
                                            text: ""
                                        }
                                    }
                                    View {
                                        width: 28 height: 2.5
                                        p_tab_comments_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                    }
                                }

                                View { width: Fill height: 1 }

                                p_danmaku_toggle := SolidView {
                                    width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                    margin: Inset { right: 12 left: 0 top: 0 bottom: 0 }
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    p_danmaku_toggle_label := Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } }
                                        text: "弹幕开"
                                    }
                                }

                                p_danmaku_send_btn := SolidView {
                                    width: Fit height: 30 flow: Down align: Align { x: 0.5 y: 1.0 }
                                    show_bg: true new_batch: true draw_bg.color: #x00000000

                                    Label {
                                        width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } margin: Inset { bottom: 3 left: 2 right: 2 top: 0 }
                                        draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_light { font_size: 11.5 line_spacing: 1.05 } }
                                        text: "发弹幕"
                                    }
                                    SolidView { width: 42 height: 1 show_bg: true draw_bg.color: #x575D68 }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            // Player body panes.
                            player_body := View {
                                width: Fill
                                height: Fill
                                flow: Overlay

                                player_intro_pane := ScrollYView {
                                    width: Fill
                                    height: Fill
                                    flow: Down

                                    View {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 14 bottom: 40 }

                                        p_info_title := Label {
                                            width: Fill height: Fit
                                            draw_text +: {
                                                color: #xFFFFFF
                                                text_style: mod.themes.lan_font_medium { font_size: 17.0 line_spacing: 1.38 }
                                            }
                                            text: ""
                                        }

                                        p_info_meta := Label {
                                            width: Fill height: Fit
                                            margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                            draw_text +: {
                                                color: #x7A808A
                                                text_style: mod.themes.lan_font_regular { font_size: 11.5 }
                                            }
                                            text: ""
                                        }

                                        p_info_desc := Label {
                                            width: Fill height: Fit
                                            margin: Inset { top: 10 left: 0 right: 0 bottom: 0 }
                                            draw_text +: {
                                                color: #x9EA4AE
                                                text_style: mod.themes.lan_font_light { font_size: 12.5 line_spacing: 1.54 }
                                            }
                                            text: ""
                                        }

                                        SolidView {
                                            width: Fill height: 1
                                            margin: Inset { top: 16 bottom: 14 left: 0 right: 0 }
                                            show_bg: true draw_bg.color: #x1F232B
                                        }

                                        // UP Row + #x1BA1E2 + 关注.
                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10

                                            RoundedView {
                                                width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true new_batch: true
                                                draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0

                                                p_up_initial := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } }
                                                    text: "U"
                                                }
                                            }

                                            View {
                                                width: Fill height: Fit flow: Down spacing: 2
                                                p_up_name := Label {
                                                    width: Fill height: Fit
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 } }
                                                    text: ""
                                                }
                                                Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                    text: "UP 主"
                                                }
                                            }

                                            p_follow_btn := RoundedView {
                                                width: Fit height: 28 padding: Inset { left: 12 right: 12 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true new_batch: true
                                                draw_bg.color: #x00000000 draw_bg.border_color: #x1BA1E2 draw_bg.border_size: 1.0 draw_bg.border_radius: 2.0

                                                p_follow_label := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                    text: "+ 关注"
                                                }
                                            }
                                        }

                                        SolidView {
                                            width: Fill height: 1
                                            margin: Inset { top: 14 bottom: 14 left: 0 right: 0 }
                                            show_bg: true draw_bg.color: #x1F232B
                                        }

                                        // 4-Column Frameless 1.5px Icon Action Bar.
                                        View {
                                            width: Fill height: Fit flow: Right

                                            p_act_like := SolidView {
                                                width: Fill height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                padding: Inset { top: 4 bottom: 4 left: 0 right: 0 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000
                                                p_like_off := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                                p_like_on := View { width: Fit height: Fit visible: false mod.widgets.IconHeartActive {} }
                                                p_like_count := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                    text: "赞"
                                                }
                                            }

                                            p_act_coin := SolidView {
                                                width: Fill height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                padding: Inset { top: 4 bottom: 4 left: 0 right: 0 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000
                                                p_coin_off := View { width: Fit height: Fit mod.widgets.IconCoin {} }
                                                p_coin_on := View { width: Fit height: Fit visible: false mod.widgets.IconCoinActive {} }
                                                p_coin_count := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                    text: "投币"
                                                }
                                            }

                                            p_act_fav := SolidView {
                                                width: Fill height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                padding: Inset { top: 4 bottom: 4 left: 0 right: 0 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000
                                                p_fav_off := View { width: Fit height: Fit mod.widgets.IconStar {} }
                                                p_fav_on := View { width: Fit height: Fit visible: false mod.widgets.IconStarActive {} }
                                                p_fav_count := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                    text: "收藏"
                                                }
                                            }

                                            p_act_share := SolidView {
                                                width: Fill height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                padding: Inset { top: 4 bottom: 4 left: 0 right: 0 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000
                                                mod.widgets.IconShare {}
                                                p_share_count := Label {
                                                    width: Fit height: Fit
                                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                    text: "转发"
                                                }
                                            }
                                        }

                                        SolidView {
                                            width: Fill height: 1
                                            margin: Inset { top: 14 bottom: 14 left: 0 right: 0 }
                                            show_bg: true draw_bg.color: #x1F232B
                                        }

                                        // Borderless P1..P4 parts strip.
                                        Label {
                                            width: Fit height: Fit
                                            margin: Inset { bottom: 10 left: 0 right: 0 top: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } }
                                            text: "选集"
                                        }

                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20

                                            p_part_0 := SolidView {
                                                width: Fit height: Fit flow: Down spacing: 6 show_bg: true draw_bg.color: #x00000000
                                                p_part_0_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } }
                                                    text: "P1"
                                                }
                                                View {
                                                    width: 24 height: 2.5
                                                    p_part_0_bar := SolidView { width: 24 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            p_part_1 := SolidView {
                                                width: Fit height: Fit flow: Down spacing: 6 show_bg: true draw_bg.color: #x00000000
                                                p_part_1_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } }
                                                    text: "P2"
                                                }
                                                View {
                                                    width: 24 height: 2.5
                                                    p_part_1_bar := SolidView { width: 24 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            p_part_2 := SolidView {
                                                width: Fit height: Fit flow: Down spacing: 6 show_bg: true draw_bg.color: #x00000000
                                                p_part_2_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } }
                                                    text: "P3"
                                                }
                                                View {
                                                    width: 24 height: 2.5
                                                    p_part_2_bar := SolidView { width: 24 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }

                                            p_part_3 := SolidView {
                                                width: Fit height: Fit flow: Down spacing: 6 show_bg: true draw_bg.color: #x00000000
                                                p_part_3_label := Label {
                                                    width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } }
                                                    text: "P4"
                                                }
                                                View {
                                                    width: 24 height: 2.5
                                                    p_part_3_bar := SolidView { width: 24 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                                }
                                            }
                                        }

                                        SolidView {
                                            width: Fill height: 1
                                            margin: Inset { top: 14 bottom: 16 left: 0 right: 0 }
                                            show_bg: true draw_bg.color: #x1F232B
                                        }

                                        // Related recommendations preview.
                                        Label {
                                            width: Fit height: Fit
                                            margin: Inset { bottom: 10 left: 0 right: 0 top: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } }
                                            text: "接下来播放"
                                        }

                                        p_related_0 := SolidView {
                                            width: Fill height: Fit flow: Down spacing: 4 padding: Inset { top: 8 bottom: 10 left: 0 right: 0 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            p_rel_0_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.3 } } text: "相关视频加载中" }
                                            p_rel_0_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "" }
                                        }
                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        p_related_1 := SolidView {
                                            width: Fill height: Fit flow: Down spacing: 4 padding: Inset { top: 10 bottom: 10 left: 0 right: 0 }
                                            visible: false show_bg: true new_batch: true draw_bg.color: #x00000000
                                            p_rel_1_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.3 } } text: "" }
                                            p_rel_1_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "" }
                                        }
                                        p_rel_1_div := SolidView { width: Fill height: 1 visible: false show_bg: true draw_bg.color: #x1F232B }

                                        p_related_2 := SolidView {
                                            width: Fill height: Fit flow: Down spacing: 4 padding: Inset { top: 10 bottom: 10 left: 0 right: 0 }
                                            visible: false show_bg: true new_batch: true draw_bg.color: #x00000000
                                            p_rel_2_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.3 } } text: "" }
                                            p_rel_2_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "" }
                                        }
                                    }
                                }

                                // Comments pane.
                                player_comments_pane := View {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    visible: false

                                    View {
                                        width: Fill height: 40 flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }

                                        c_sort_count := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                            text: "评论"
                                        }
                                        c_sort_hot := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            margin: Inset { right: 14 left: 0 top: 0 bottom: 0 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            c_sort_hot_label := Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                                text: "热门"
                                            }
                                        }
                                        c_sort_time := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            c_sort_time_label := Label {
                                                width: Fit height: Fit
                                                draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                                text: "最新"
                                            }
                                        }
                                    }
                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                    comment_list := mod.widgets.CommentList {}
                                }

                                // Right-slide nested replies sub-page (楼中楼).
                                player_nested_replies := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000
                                    visible: false

                                    View {
                                        width: Fill height: 42 flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 6 right: 16 top: 0 bottom: 0 }
                                        spacing: 4

                                        p_nested_back_btn := SolidView {
                                            width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            mod.widgets.IconBack {}
                                        }

                                        p_nested_title := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 } }
                                            text: "回复详情"
                                        }
                                    }

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 16 right: 16 top: 12 bottom: 12 }
                                        spacing: 6

                                        p_nested_root_author := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 12.5 } }
                                            text: ""
                                        }

                                        p_nested_root_body := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_light { font_size: 13.5 line_spacing: 1.48 } }
                                            text: ""
                                        }
                                    }

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit
                                        padding: Inset { left: 16 right: 16 top: 8 bottom: 4 }
                                        Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } }
                                            text: "全部回复"
                                        }
                                    }

                                    nested_reply_list := mod.widgets.NestedReplyList {}
                                }
                            }

                            player_safe_bottom := View { width: Fill height: 0 }
                        }

                        // ==================== PLAYER L2 4-TAB CONTROL CENTER HALF-SHEET ====================
                        player_l2_layer := View {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            visible: false

                            player_l2_backdrop := SolidView {
                                width: Fill height: Fill
                                show_bg: true
                                draw_bg.color: #x0000008F
                            }

                            View {
                                width: Fill
                                height: Fill
                                flow: Down
                                align: Align { x: 0.0 y: 1.0 }

                                player_l2_sheet := SolidView {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x0A0B0D

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit
                                        align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 0 right: 0 top: 10 bottom: 6 }
                                        RoundedView {
                                            width: 36 height: 3
                                            show_bg: true
                                            draw_bg.color: #xFFFFFF38
                                            draw_bg.border_radius: 2.0
                                        }
                                    }

                                    // 4-tab strip with crisp #x1BA1E2 active underline.
                                    View {
                                        width: Fill height: 36 flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }
                                        spacing: 22

                                        l2_tab_playback := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            l2_tab_playback_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "播控" }
                                            View {
                                                width: 28 height: 2.5
                                                l2_tab_playback_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                            }
                                        }
                                        l2_tab_danmaku := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            l2_tab_danmaku_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "弹幕" }
                                            View {
                                                width: 28 height: 2.5
                                                l2_tab_danmaku_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                            }
                                        }
                                        l2_tab_quality := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            l2_tab_quality_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "画质与字幕" }
                                            View {
                                                width: 52 height: 2.5
                                                l2_tab_quality_bar := SolidView { width: 52 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                            }
                                        }
                                        l2_tab_tools := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            l2_tab_tools_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "工具" }
                                            View {
                                                width: 28 height: 2.5
                                                l2_tab_tools_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 }
                                            }
                                        }
                                    }

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                    // Tab 1: 播控
                                    l2_pane_playback := View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 16 right: 16 top: 14 bottom: 16 }
                                        spacing: 12

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "播放倍速" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 14
                                            l2_speed_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "0.5x" } }
                                            l2_speed_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "0.75x" } }
                                            l2_speed_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "1.0x" } }
                                            l2_speed_3 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_3_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "1.25x" } }
                                            l2_speed_4 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_4_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "1.5x" } }
                                            l2_speed_5 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_speed_5_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "2.0x" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "画面比例" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_aspect_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_aspect_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "适应" } }
                                            l2_aspect_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_aspect_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "铺满" } }
                                            l2_aspect_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_aspect_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "16:9" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "定时关闭" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_timer_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_timer_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "关" } }
                                            l2_timer_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_timer_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "播完当前" } }
                                            l2_timer_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_timer_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "15分" } }
                                            l2_timer_3 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_timer_3_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "30分" } }
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        l2_row_remember_speed := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "记忆倍速" }
                                            l2_toggle_remember_speed := mod.widgets.WpToggle {}
                                        }
                                        l2_row_bg_audio := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "后台听视频" }
                                            l2_toggle_bg_audio := mod.widgets.WpToggle {}
                                        }
                                    }

                                    // Tab 2: 弹幕
                                    l2_pane_danmaku := View {
                                        width: Fill height: Fit flow: Down visible: false
                                        padding: Inset { left: 16 right: 16 top: 14 bottom: 16 }
                                        spacing: 12

                                        l2_row_dm_enabled := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "弹幕显示" }
                                            l2_toggle_dm_enabled := mod.widgets.WpToggle {}
                                        }
                                        l2_row_dm_mask := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "智能防人物遮挡（Zig Mask）" }
                                            l2_toggle_dm_mask := mod.widgets.WpToggle {}
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "不透明度" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_dm_op_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_op_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "50%" } }
                                            l2_dm_op_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_op_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "75%" } }
                                            l2_dm_op_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_op_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "90%" } }
                                            l2_dm_op_3 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_op_3_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "100%" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "显示区域" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_dm_area_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_area_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "1/4屏" } }
                                            l2_dm_area_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_area_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "半屏" } }
                                            l2_dm_area_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_area_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "满屏" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "弹幕字号" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_dm_font_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_font_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "小" } }
                                            l2_dm_font_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_font_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "标准" } }
                                            l2_dm_font_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_dm_font_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "大" } }
                                        }
                                    }

                                    // Tab 3: 画质与字幕
                                    l2_pane_quality := View {
                                        width: Fill height: Fit flow: Down visible: false
                                        padding: Inset { left: 16 right: 16 top: 14 bottom: 16 }
                                        spacing: 12

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "清晰度" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 14
                                            l2_q_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_q_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "4K" } }
                                            l2_q_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_q_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "1080P60" } }
                                            l2_q_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_q_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "1080P" } }
                                            l2_q_3 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_q_3_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "720P" } }
                                            l2_q_4 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_q_4_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "360P" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "编码偏好" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_codec_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_codec_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "AV1" } }
                                            l2_codec_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_codec_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "HEVC" } }
                                            l2_codec_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_codec_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "AVC" } }
                                        }

                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "字幕" }
                                        View {
                                            width: Fill height: Fit flow: Right spacing: 20
                                            l2_sub_0 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_sub_0_lbl := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } } text: "关" } }
                                            l2_sub_1 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_sub_1_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "中文 AI" } }
                                            l2_sub_2 := SolidView { width: Fit height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 l2_sub_2_lbl := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "双语" } }
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                                        Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } }
                                            text: "原生零拷贝桥接  127.0.0.1 环回代理"
                                        }
                                    }

                                    // Tab 4: 工具
                                    l2_pane_tools := View {
                                        width: Fill height: Fit flow: Down visible: false
                                        padding: Inset { left: 16 right: 16 top: 14 bottom: 16 }
                                        spacing: 12

                                        l2_row_audio_only := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "听视频模式" }
                                            l2_toggle_audio_only := mod.widgets.WpToggle {}
                                        }
                                        l2_row_mirrored := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "镜像翻转" }
                                            l2_toggle_mirrored := mod.widgets.WpToggle {}
                                        }
                                        l2_row_wifi_only := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "仅 Wi-Fi 播放" }
                                            l2_toggle_wifi_only := mod.widgets.WpToggle {}
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        l2_copy_link_btn := SolidView {
                                            width: Fit height: 32 align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 12 top: 0 bottom: 0 }
                                            show_bg: true new_batch: true draw_bg.color: #x00000000
                                            Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "复制视频链接" }
                                        }

                                        l2_engine_diag := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } }
                                            text: "zig-core 弹幕 + 蒙版 + 64 KiB 环形缓冲就绪"
                                        }
                                    }

                                    l2_safe_bottom := View { width: Fill height: 0 }
                                }
                            }
                        }

                        // ==================== PLAYER DANMAKU COMPOSER ====================
                        player_dm_composer_layer := View {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            visible: false

                            dm_composer_backdrop := SolidView {
                                width: Fill height: Fill
                                show_bg: true
                                draw_bg.color: #x00000080
                            }

                            View {
                                width: Fill
                                height: Fill
                                flow: Down
                                align: Align { x: 0.0 y: 1.0 }

                                dm_composer_sheet := SolidView {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x0A0B0D

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 16 right: 16 top: 12 bottom: 14 }
                                        spacing: 10

                                        View {
                                            width: Fill height: 38 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8

                                            dm_composer_input := TextInput {
                                                width: Fill
                                                height: 34
                                                empty_text: "发个友善的弹幕见证当下"
                                                draw_bg +: {
                                                    pixel: fn() {
                                                        return vec4(0.0 0.0 0.0 0.0)
                                                    }
                                                }
                                                draw_text +: {
                                                    color: #xFFFFFF
                                                    text_style: mod.themes.lan_font_light { font_size: 14.0 }
                                                }
                                            }

                                            dm_composer_send_btn := SolidView {
                                                width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                                padding: Inset { left: 8 right: 2 top: 0 bottom: 0 }
                                                show_bg: true new_batch: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "发送" }
                                            }
                                        }

                                        SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }

                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12

                                            Label { width: Fit height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "颜色" }

                                            dm_swatch_0 := SolidView {
                                                width: 24 height: 24 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                dm_swatch_0_ring := RoundedView {
                                                    width: 20 height: 20 show_bg: true
                                                    draw_bg.color: #xFFFFFF draw_bg.border_color: #x1BA1E2 draw_bg.border_size: 2.0 draw_bg.border_radius: 2.0
                                                }
                                            }
                                            dm_swatch_1 := SolidView {
                                                width: 24 height: 24 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                dm_swatch_1_ring := RoundedView {
                                                    width: 20 height: 20 show_bg: true
                                                    draw_bg.color: #x38BDF8 draw_bg.border_color: #x242830 draw_bg.border_size: 1.0 draw_bg.border_radius: 2.0
                                                }
                                            }
                                            dm_swatch_2 := SolidView {
                                                width: 24 height: 24 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                dm_swatch_2_ring := RoundedView {
                                                    width: 20 height: 20 show_bg: true
                                                    draw_bg.color: #xFFD54F draw_bg.border_color: #x242830 draw_bg.border_size: 1.0 draw_bg.border_radius: 2.0
                                                }
                                            }
                                            dm_swatch_3 := SolidView {
                                                width: 24 height: 24 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                dm_swatch_3_ring := RoundedView {
                                                    width: 20 height: 20 show_bg: true
                                                    draw_bg.color: #xFF7043 draw_bg.border_color: #x242830 draw_bg.border_size: 1.0 draw_bg.border_radius: 2.0
                                                }
                                            }
                                            dm_swatch_4 := SolidView {
                                                width: 24 height: 24 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                dm_swatch_4_ring := RoundedView {
                                                    width: 20 height: 20 show_bg: true
                                                    draw_bg.color: #x81C784 draw_bg.border_color: #x242830 draw_bg.border_size: 1.0 draw_bg.border_radius: 2.0
                                                }
                                            }
                                        }

                                        dm_composer_hint := Label {
                                            width: Fill height: Fit
                                            draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 } }
                                            text: "游客模式下发送将保存草稿并引导登录"
                                        }
                                    }

                                    dm_composer_safe_bottom := View { width: Fill height: 0 }
                                }
                            }
                        }
                    }

                    // ==================== LAYER 4: FRAMELESS SEARCH OVERLAY ====================
                    search_overlay := SolidView {
                        width: Fill
                        height: Fill
                        flow: Down
                        show_bg: true
                        new_batch: true
                        draw_bg.color: #x000000
                        visible: false

                        search_overlay_safe_top := View { width: Fill height: 0 }

                        View {
                            width: Fill height: 48 flow: Right align: Align { x: 0.0 y: 0.5 }
                            padding: Inset { left: 16 right: 8 top: 0 bottom: 0 }

                            Label {
                                width: Fill height: Fit
                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 24.0 } }
                                text: "搜索"
                            }

                            search_close_btn := SolidView {
                                width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                show_bg: true draw_bg.color: #x00000000
                                mod.widgets.IconCloseDown {}
                            }
                        }

                        // Borderless search input with #x1BA1E2 bottom hairline.
                        View {
                            width: Fill height: Fit flow: Down
                            padding: Inset { left: 16 right: 16 top: 2 bottom: 12 }

                            View {
                                width: Fill height: 42 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8

                                mod.widgets.IconSearchCyan {}

                                search_input := TextInput {
                                    width: Fill
                                    height: 36
                                    empty_text: "搜索视频、番剧或 UP 主"
                                    draw_bg +: {
                                        pixel: fn() {
                                            return vec4(0.0 0.0 0.0 0.0)
                                        }
                                    }
                                    draw_text +: {
                                        color: #xFFFFFF
                                        text_style: mod.themes.lan_font_light { font_size: 15.0 }
                                    }
                                }

                                search_clear_btn := SolidView {
                                    width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                    padding: Inset { left: 6 right: 6 top: 0 bottom: 0 }
                                    show_bg: true new_batch: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                        text: "清空"
                                    }
                                }

                                search_submit_btn := SolidView {
                                    width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                    padding: Inset { left: 6 right: 2 top: 0 bottom: 0 }
                                    show_bg: true new_batch: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 } }
                                        text: "搜索"
                                    }
                                }
                            }

                            SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                        }

                        search_hot_section := View {
                            width: Fill height: Fit flow: Down
                            padding: Inset { left: 16 right: 16 top: 8 bottom: 10 }

                            Label {
                                width: Fit height: Fit
                                margin: Inset { bottom: 10 left: 0 right: 0 top: 0 }
                                draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                text: "热门搜索"
                            }

                            hot_word_0 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "01" }
                                    hot_word_0_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "纪录片" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }

                            hot_word_1 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "02" }
                                    hot_word_1_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "Rust 异步" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }

                            hot_word_2 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "03" }
                                    hot_word_2_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "音乐现场" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }

                            hot_word_3 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "04" }
                                    hot_word_3_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "数码评测" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }

                            hot_word_4 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "05" }
                                    hot_word_4_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "独立游戏" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }

                            hot_word_5 := SolidView {
                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                    padding: Inset { left: 0 right: 0 top: 10 bottom: 10 }
                                    Label { width: 22 height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_medium { font_size: 12.5 } } text: "06" }
                                    hot_word_5_lbl := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFFE6 text_style: mod.themes.lan_font_light { font_size: 14.5 } } text: "动画短片" }
                                }
                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }
                            }
                        }

                        View {
                            width: Fill height: Fit
                            padding: Inset { left: 16 right: 16 top: 6 bottom: 8 }

                            search_status_label := Label {
                                width: Fill height: Fit
                                draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } }
                                text: ""
                            }
                        }

                        search_result_list := mod.widgets.SearchResultList {}

                        search_overlay_safe_bottom := View { width: Fill height: 0 }
                    }

                    // ==================== LAYER 5: FRAMELESS LOGIN OVERLAY ====================
                    login_overlay := SolidView {
                        width: Fill
                        height: Fill
                        flow: Down
                        show_bg: true
                        new_batch: true
                        draw_bg.color: #x000000
                        visible: false

                        login_safe_top := View { width: Fill height: 0 }

                        View {
                            width: Fill height: 48 flow: Right align: Align { x: 0.0 y: 0.5 }
                            padding: Inset { left: 16 right: 8 top: 0 bottom: 0 }

                            Label {
                                width: Fill height: Fit
                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 24.0 } }
                                text: "账号登录"
                            }

                            login_close_btn := SolidView {
                                width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                show_bg: true draw_bg.color: #x00000000
                                mod.widgets.IconCloseDown {}
                            }
                        }

                        ScrollYView {
                            width: Fill height: Fill flow: Down

                            View {
                                width: Fill height: Fit flow: Down
                                padding: Inset { left: 18 right: 18 top: 16 bottom: 48 }
                                spacing: 14

                                login_intent_note_wrap := View {
                                    width: Fill height: Fit flow: Down visible: false
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 4 }

                                    login_intent_note := Label {
                                        width: Fill height: Fit
                                        draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.4 } }
                                        text: ""
                                    }
                                    SolidView { width: Fill height: 1 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x1BA1E2 }
                                }

                                Label {
                                    width: Fit height: Fit
                                    draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                    text: "Web 扫码登录"
                                }

                                Label {
                                    width: Fill height: Fit
                                    draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_light { font_size: 13.5 line_spacing: 1.5 } }
                                    text: "请求官方 Web 扫码凭据并在本机内存中隔离会话，不会写入明文文件"
                                }

                                View {
                                    width: Fill height: Fit flow: Right spacing: 20

                                    login_qr_btn := SolidView {
                                        width: Fit height: Fit padding: Inset { left: 0 right: 8 top: 6 bottom: 6 }
                                        show_bg: true new_batch: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 14.0 } }
                                            text: "获取扫码凭据"
                                        }
                                    }

                                    login_qr_poll_btn := SolidView {
                                        width: Fit height: Fit padding: Inset { left: 0 right: 8 top: 6 bottom: 6 }
                                        show_bg: true new_batch: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 14.0 } }
                                            text: "检查扫码状态"
                                        }
                                    }
                                }

                                login_qr_wrap := View {
                                    width: Fit
                                    height: Fit
                                    visible: false
                                    margin: Inset { top: 4 bottom: 4 left: 0 right: 0 }

                                    login_qr_view := mod.widgets.QrCodeView {
                                        width: 188
                                        height: 188
                                    }
                                }

                                login_qr_status := Label {
                                    width: Fill height: Fit
                                    draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.4 } }
                                    text: "尚未发起扫码登录"
                                }

                                login_qr_url := Label {
                                    width: Fill height: Fit
                                    draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.4 } }
                                    text: ""
                                }

                                SolidView { width: Fill height: 1 margin: Inset { top: 8 bottom: 8 left: 0 right: 0 } show_bg: true draw_bg.color: #x242830 }

                                Label {
                                    width: Fit height: Fit
                                    draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } }
                                    text: "导入 Cookie 凭据"
                                }

                                View {
                                    width: Fill height: Fit flow: Down

                                    login_cookie_input := TextInput {
                                        width: Fill
                                        height: 36
                                        empty_text: "粘贴包含 SESSDATA 的 Cookie 请求头"
                                        draw_bg +: {
                                            pixel: fn() {
                                                return vec4(0.0 0.0 0.0 0.0)
                                            }
                                        }
                                        draw_text +: {
                                            color: #xFFFFFF
                                            text_style: mod.themes.lan_font_light { font_size: 13.5 }
                                        }
                                    }
                                    SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                }

                                login_cookie_submit := SolidView {
                                    width: Fit height: Fit padding: Inset { left: 0 right: 12 top: 6 bottom: 6 }
                                    show_bg: true new_batch: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 14.0 } }
                                        text: "验证并登录"
                                    }
                                }

                                login_error_label := Label {
                                    width: Fill height: Fit
                                    draw_text +: { color: #xE57373 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.4 } }
                                    text: ""
                                }
                            }
                        }

                        login_safe_bottom := View { width: Fill height: 0 }
                    }

                    // ==================== LAYER 6: FLAT HAIRLINE TOAST & EXIT GUARD ====================
                    toast_layer := View {
                        width: Fill
                        height: Fill
                        flow: Down
                        align: Align { x: 0.0 y: 1.0 }
                        padding: Inset { left: 16 right: 16 top: 0 bottom: 86 }
                        visible: false

                        toast_bar := SolidView {
                            width: Fill
                            height: Fit
                            flow: Down
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x0A0B0DF2

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1BA1E2 }

                            View {
                                width: Fill height: Fit
                                padding: Inset { left: 14 right: 14 top: 10 bottom: 10 }

                                toast_label := Label {
                                    width: Fill
                                    height: Fit
                                    draw_text +: {
                                        color: #xFFFFFF
                                        text_style: mod.themes.lan_font_regular { font_size: 12.5 }
                                    }
                                    text: ""
                                }
                            }
                        }
                    }

                    exit_toast_layer := View {
                        width: Fill
                        height: Fill
                        flow: Down
                        align: Align { x: 0.0 y: 1.0 }
                        padding: Inset { left: 16 right: 16 top: 0 bottom: 84 }
                        visible: false

                        exit_toast_bar := SolidView {
                            width: Fill
                            height: Fit
                            flow: Down
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x0A0B0D

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                            View {
                                width: Fill height: Fit
                                padding: Inset { left: 14 right: 14 top: 12 bottom: 9 }

                                exit_toast_label := Label {
                                    width: Fill
                                    height: Fit
                                    draw_text +: {
                                        color: #xFFFFFF
                                        text_style: mod.themes.lan_font_regular { font_size: 13.0 }
                                    }
                                    text: "再按一次返回退出应用"
                                }
                            }

                            SolidView {
                                width: Fill
                                height: 2
                                flow: Right
                                show_bg: true
                                draw_bg.color: #xFFFFFF20

                                exit_toast_fill := SolidView {
                                    width: Fill
                                    height: 2
                                    show_bg: true
                                    draw_bg.color: #x1BA1E2
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    pub ui: WidgetRef,
    #[rust]
    pub state: AppState,
    #[rust]
    pub bridge: Option<CoreBridge>,
    #[rust]
    pub danmaku_engine: Option<lan_zig_ffi::DanmakuEngine>,
    #[rust]
    pub anim_next_frame: NextFrame,
    #[rust]
    pub shell_drag_start: Option<Vec2d>,
    #[rust]
    pub shell_drag_axis: u8,
    #[rust]
    pub shell_drag_dx: f64,
    #[rust]
    pub pivot_parallax_offset: f64,
    #[rust]
    pub pivot_parallax_target: f64,
    #[rust]
    pub story_slide_offset: f64,
    #[rust]
    pub story_slide_target: f64,
    #[rust]
    pub channel_slide_offset: f64,
    #[rust]
    pub last_anim_time: Option<f64>,
    #[rust]
    pub last_player_tick: Option<f64>,
    #[rust]
    pub stage_drag_start: Option<Vec2d>,
    #[rust]
    pub stage_drag_axis: u8,
    #[rust]
    pub stage_drag_origin_val: f32,
    #[rust]
    pub stage_press_time: Option<std::time::Instant>,
    #[rust]
    pub stage_long_press_fired: bool,
    #[rust]
    pub stage_hud_hide_at: Option<std::time::Instant>,
    #[rust]
    pub return_overlay_after_login: crate::state::OverlayPage,
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.startup(cx);
    }

    fn handle_signal(&mut self, cx: &mut Cx) {
        self.handle_signals(cx);
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_widget_actions(cx, actions);
    }

    fn handle_back_pressed(&mut self, cx: &mut Cx) -> bool {
        self.on_back_pressed(cx)
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        crate::theme::script_mod(vm);
        crate::turnstile::script_mod(vm);
        crate::qr_widget::script_mod(vm);
        crate::widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if let Event::WindowGeomChange(ev) = event {
            self.handle_geom_change(cx, ev);
        }
        self.match_event(cx, event);
        self.handle_anim_frame(cx, event);
        self.handle_shell_swipe(cx, event);
        self.handle_ui_hits(cx, event);
        self.ui
            .handle_event(cx, event, &mut Scope::with_data(&mut self.state));
        self.drain_intents(cx);
    }
}
