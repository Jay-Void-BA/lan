// 「岚」（Lan）Makepad 2.0 mobile client entrypoint — Metro UI v3 (OLED Pure Black).
// No src/lib.rs: app_main! lives directly in src/main.rs for Android JNI_OnLoad and iOS UIApplicationMain.
// SPDX-License-Identifier: GPL-3.0-only

pub use makepad_widgets;
use makepad_widgets::*;

mod app;
mod art;
mod bridge;
mod mini_bar;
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

                                // 3-second Bluetooth disconnect soft-suspend countdown strip.
                                soft_suspend_banner := SolidView {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    visible: false
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x0D141B

                                    View {
                                        width: Fill
                                        height: 38
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 12 top: 0 bottom: 0 }
                                        spacing: 12

                                        soft_suspend_label := Label {
                                            width: Fill
                                            height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: {
                                                color: #xF3F5F8
                                                text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 }
                                            }
                                            text: "蓝牙已断开 2.4 秒后暂停"
                                        }

                                        soft_suspend_resume_btn := SolidView {
                                            width: Fit
                                            height: 28
                                            align: Align { x: 0.5 y: 0.5 }
                                            padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                            show_bg: true
                                            draw_bg.color: #x00000000

                                            Label {
                                                width: Fit
                                                height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: {
                                                    color: #x1BA1E2
                                                    text_style: mod.themes.lan_font_medium { font_size: 12.5 line_spacing: 1.05 }
                                                }
                                                text: "继续播放"
                                            }
                                        }
                                    }

                                    SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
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

                                    // ---------------- DYNAMIC (Single-Column Editorial Feed) ----------------
                                    page_dynamic := ScrollYView {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        visible: false

                                        View {
                                            width: Fill
                                            height: Fit
                                            flow: Down
                                            padding: Inset { left: 16 right: 16 top: 10 bottom: 72 }

                                            // 全部 / 视频 / 图文 sub-filter strip with crisp #x1BA1E2 underline + 消息 badge entry.
                                            View {
                                                width: Fill
                                                height: 36
                                                flow: Right
                                                align: Align { x: 0.0 y: 0.5 }
                                                spacing: 22

                                                dyn_filter_all := SolidView {
                                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                    show_bg: true draw_bg.color: #x00000000
                                                    dyn_filter_all_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "全部" }
                                                    View { width: 28 height: 2.5 dyn_filter_all_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                                }
                                                dyn_filter_video := SolidView {
                                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                    show_bg: true draw_bg.color: #x00000000
                                                    dyn_filter_video_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } } text: "视频" }
                                                    View { width: 28 height: 2.5 dyn_filter_video_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                                }
                                                dyn_filter_article := SolidView {
                                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                                    show_bg: true draw_bg.color: #x00000000
                                                    dyn_filter_article_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } } text: "图文" }
                                                    View { width: 28 height: 2.5 dyn_filter_article_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                                }
                                                dyn_message_btn := SolidView {
                                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                    View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 4
                                                        dyn_message_icon := View { width: Fit height: Fit mod.widgets.IconComment {} }
                                                        dyn_message_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 } } text: "消息" }
                                                    }
                                                    dyn_message_badge := Label { width: Fit height: Fit margin: Inset { left: 0 top: 0 right: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_bold { font_size: 10.0 } } text: "" }
                                                }
                                            }

                                            // Following UP avatar strip with unread cyan dots & crimson LIVE badges.
                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                margin: Inset { top: 12 left: 0 right: 0 bottom: 10 }

                                                Label { width: Fit height: Fit margin: Inset { bottom: 8 left: 0 right: 0 top: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "关注 UP 主" }

                                                View {
                                                    width: Fill
                                                    height: 54
                                                    flow: Right
                                                    align: Align { x: 0.0 y: 0.5 }
                                                    spacing: 14

                                                    dyn_portal_0 := View { width: Fit height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                        RoundedView { width: 44 height: 44 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                            dyn_portal_0_label := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                        }
                                                        View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 2
                                                            dyn_portal_0_live := SolidView { width: 10 height: 10 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #xE53935 visible: false }
                                                            dyn_portal_0_dot := SolidView { width: 6 height: 6 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x1BA1E2 visible: false }
                                                        }
                                                    }
                                                    dyn_portal_1 := View { width: Fit height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                        RoundedView { width: 44 height: 44 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                            dyn_portal_1_label := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                        }
                                                        View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 2
                                                            dyn_portal_1_live := SolidView { width: 10 height: 10 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #xE53935 visible: false }
                                                            dyn_portal_1_dot := SolidView { width: 6 height: 6 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x1BA1E2 visible: false }
                                                        }
                                                    }
                                                    dyn_portal_2 := View { width: Fit height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                        RoundedView { width: 44 height: 44 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                            dyn_portal_2_label := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                        }
                                                        View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 2
                                                            dyn_portal_2_live := SolidView { width: 10 height: 10 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #xE53935 visible: false }
                                                            dyn_portal_2_dot := SolidView { width: 6 height: 6 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x1BA1E2 visible: false }
                                                        }
                                                    }
                                                    dyn_portal_3 := View { width: Fit height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                        RoundedView { width: 44 height: 44 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                            dyn_portal_3_label := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                        }
                                                        View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 2
                                                            dyn_portal_3_live := SolidView { width: 10 height: 10 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #xE53935 visible: false }
                                                            dyn_portal_3_dot := SolidView { width: 6 height: 6 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x1BA1E2 visible: false }
                                                        }
                                                    }
                                                    dyn_portal_4 := View { width: Fit height: Fit flow: Down align: Align { x: 0.5 y: 0.5 } spacing: 5
                                                        SolidView { width: 44 height: 44 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13
                                                            dyn_portal_4_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "U" }
                                                        }
                                                        View { width: Fit height: Fit flow: Right align: Align { x: 0.5 y: 0.5 } spacing: 2
                                                            dyn_portal_4_live := SolidView { width: 10 height: 10 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #xE53935 visible: false }
                                                            dyn_portal_4_dot := SolidView { width: 6 height: 6 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x1BA1E2 visible: false }
                                                        }
                                                    }
                                                }
                                            }

                                            // Single-column dynamic posts with inline Like / Comment / Forward.
                                            dyn_post_0 := SolidView {
                                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 0 left: 0 right: 0 bottom: 16 }
                                                dyn_post_0_head := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                    RoundedView { width: 36 height: 36 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        dyn_post_0_avatar := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                    }
                                                    View { width: Fill height: Fit flow: Down
                                                        dyn_post_0_author := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "" }
                                                        dyn_post_0_time := Label { width: Fill height: Fit margin: Inset { top: 2 left: 0 right: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                dyn_post_0_text := Label { width: Fill height: Fit margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.4 } } text: "" }
                                                dyn_post_0_cover_box := View { width: Fill height: 72 flow: Overlay clip_x: true clip_y: true margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x0A0B0D visible: false
                                                    dyn_post_0_cover_img := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                }
                                                dyn_post_0_actions := View { width: Fill height: 28 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 26 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                    dyn_post_0_like_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        dyn_post_0_like_icon := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                                        dyn_post_0_like_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_0_comment_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconComment {}
                                                        dyn_post_0_comment_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_0_forward_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconShare {}
                                                        dyn_post_0_forward_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                }
                                            }

                                            dyn_post_1 := SolidView {
                                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 0 left: 0 right: 0 bottom: 16 }
                                                dyn_post_1_head := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                    RoundedView { width: 36 height: 36 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        dyn_post_1_avatar := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                    }
                                                    View { width: Fill height: Fit flow: Down
                                                        dyn_post_1_author := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "" }
                                                        dyn_post_1_time := Label { width: Fill height: Fit margin: Inset { top: 2 left: 0 right: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                dyn_post_1_text := Label { width: Fill height: Fit margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.4 } } text: "" }
                                                dyn_post_1_cover_box := View { width: Fill height: 72 flow: Overlay clip_x: true clip_y: true margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x0A0B0D visible: false
                                                    dyn_post_1_cover_img := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                }
                                                dyn_post_1_actions := View { width: Fill height: 28 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 26 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                    dyn_post_1_like_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        dyn_post_1_like_icon := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                                        dyn_post_1_like_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_1_comment_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconComment {}
                                                        dyn_post_1_comment_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_1_forward_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconShare {}
                                                        dyn_post_1_forward_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                }
                                            }

                                            dyn_post_2 := SolidView {
                                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 0 left: 0 right: 0 bottom: 16 }
                                                dyn_post_2_head := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                    RoundedView { width: 36 height: 36 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        dyn_post_2_avatar := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                    }
                                                    View { width: Fill height: Fit flow: Down
                                                        dyn_post_2_author := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "" }
                                                        dyn_post_2_time := Label { width: Fill height: Fit margin: Inset { top: 2 left: 0 right: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                dyn_post_2_text := Label { width: Fill height: Fit margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.4 } } text: "" }
                                                dyn_post_2_cover_box := View { width: Fill height: 72 flow: Overlay clip_x: true clip_y: true margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x0A0B0D visible: false
                                                    dyn_post_2_cover_img := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                }
                                                dyn_post_2_actions := View { width: Fill height: 28 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 26 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                    dyn_post_2_like_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        dyn_post_2_like_icon := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                                        dyn_post_2_like_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_2_comment_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconComment {}
                                                        dyn_post_2_comment_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_2_forward_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconShare {}
                                                        dyn_post_2_forward_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                }
                                            }

                                            dyn_post_3 := SolidView {
                                                width: Fill height: Fit flow: Down show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 0 left: 0 right: 0 bottom: 16 }
                                                dyn_post_3_head := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                    RoundedView { width: 36 height: 36 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        dyn_post_3_avatar := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_medium { font_size: 14.0 } } text: "U" }
                                                    }
                                                    View { width: Fill height: Fit flow: Down
                                                        dyn_post_3_author := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "" }
                                                        dyn_post_3_time := Label { width: Fill height: Fit margin: Inset { top: 2 left: 0 right: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                dyn_post_3_text := Label { width: Fill height: Fit margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.4 } } text: "" }
                                                dyn_post_3_cover_box := View { width: Fill height: 72 flow: Overlay clip_x: true clip_y: true margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x0A0B0D visible: false
                                                    dyn_post_3_cover_img := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                }
                                                dyn_post_3_actions := View { width: Fill height: 28 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 26 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 }
                                                    dyn_post_3_like_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        dyn_post_3_like_icon := View { width: Fit height: Fit mod.widgets.IconHeart {} }
                                                        dyn_post_3_like_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_3_comment_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconComment {}
                                                        dyn_post_3_comment_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
                                                    dyn_post_3_forward_btn := SolidView { width: Fit height: 24 flow: Right align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                        mod.widgets.IconShare {}
                                                        dyn_post_3_forward_count := Label { width: Fit height: Fit padding: Inset { left: 4 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.05 } } text: "" }
                                                    }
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

                                            // ---------------- 历史 (resume cyan bars + delete) ----------------
                                            lib_history := View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                padding: Inset { left: 16 right: 16 top: 14 bottom: 96 }

                                                lib_history_row_0 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_history_0_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_history_0_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_history_0_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        View { width: Fill height: 3 flow: Right margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                                                            SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #xFFFFFF28 flow: Right
                                                                lib_history_0_bar_fill := SolidView { width: 50 height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                                            }
                                                        }
                                                    }
                                                    lib_history_0_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                                lib_history_row_1 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_history_1_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_history_1_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_history_1_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        View { width: Fill height: 3 flow: Right margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                                                            SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #xFFFFFF28 flow: Right
                                                                lib_history_1_bar_fill := SolidView { width: 50 height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                                            }
                                                        }
                                                    }
                                                    lib_history_1_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                                lib_history_row_2 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_history_2_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_history_2_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_history_2_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        View { width: Fill height: 3 flow: Right margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                                                            SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #xFFFFFF28 flow: Right
                                                                lib_history_2_bar_fill := SolidView { width: 50 height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                                            }
                                                        }
                                                    }
                                                    lib_history_2_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                                lib_history_row_3 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_history_3_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_history_3_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_history_3_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        View { width: Fill height: 3 flow: Right margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                                                            SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #xFFFFFF28 flow: Right
                                                                lib_history_3_bar_fill := SolidView { width: 50 height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                                            }
                                                        }
                                                    }
                                                    lib_history_3_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                            }

                                            // ---------------- 追番 (3-col OGV poster grid + OGV detail) ----------------
                                            lib_bangumi := View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                padding: Inset { left: 16 right: 16 top: 14 bottom: 96 }
                                                visible: false

                                                View { width: Fill height: Fit flow: Down spacing: 14
                                                    View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 10
                                                        View { width: Fill height: Fit flow: Down spacing: 6
                                                            lib_bangumi_poster_0 := SolidView { width: Fill height: 148 flow: Overlay clip_x: true clip_y: true show_bg: true draw_bg.color: #x0D0F13
                                                                lib_bangumi_0_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                            }
                                                            lib_bangumi_title_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.2 } } text: "" }
                                                            lib_bangumi_prog_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.1 } } text: "" }
                                                        }
                                                        View { width: Fill height: Fit flow: Down spacing: 6
                                                            lib_bangumi_poster_1 := SolidView { width: Fill height: 148 flow: Overlay clip_x: true clip_y: true show_bg: true draw_bg.color: #x0D0F13
                                                                lib_bangumi_1_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                            }
                                                            lib_bangumi_title_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.2 } } text: "" }
                                                            lib_bangumi_prog_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.1 } } text: "" }
                                                        }
                                                        View { width: Fill height: Fit flow: Down spacing: 6
                                                            lib_bangumi_poster_2 := SolidView { width: Fill height: 148 flow: Overlay clip_x: true clip_y: true show_bg: true draw_bg.color: #x0D0F13
                                                                lib_bangumi_2_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                            }
                                                            lib_bangumi_title_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.2 } } text: "" }
                                                            lib_bangumi_prog_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.1 } } text: "" }
                                                        }
                                                    }
                                                    View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 10
                                                        View { width: Fill height: Fit flow: Down spacing: 6
                                                            lib_bangumi_poster_3 := SolidView { width: Fill height: 148 flow: Overlay clip_x: true clip_y: true show_bg: true draw_bg.color: #x0D0F13
                                                                lib_bangumi_3_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                            }
                                                            lib_bangumi_title_3 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.2 } } text: "" }
                                                            lib_bangumi_prog_3 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.1 } } text: "" }
                                                        }
                                                        View { width: Fill height: 1 }
                                                        View { width: Fill height: 1 }
                                                    }
                                                }

                                                lib_ogv_detail := View { width: Fill height: Fit flow: Down visible: false margin: Inset { top: 18 left: 0 right: 0 bottom: 0 }
                                                    View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                        lib_ogv_back_btn := SolidView { width: 34 height: 34 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000 mod.widgets.IconBack {} }
                                                        lib_ogv_title := Label { width: Fill height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 15.0 } } text: "" }
                                                    }
                                                    lib_ogv_evaluate := Label { width: Fill height: Fit margin: Inset { top: 6 left: 0 right: 0 bottom: 6 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" }
                                                    View { width: Fill height: Fit flow: Down
                                                        Label { width: Fit height: Fit margin: Inset { bottom: 6 left: 0 right: 0 top: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "选集" }
                                                        View { width: Fill height: Fit flow: Right spacing: 10
                                                            lib_ogv_ep_0 := SolidView { width: Fit height: 30 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" } }
                                                            lib_ogv_ep_1 := SolidView { width: Fit height: 30 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 Label { width: Fit height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" } }
                                                            lib_ogv_ep_2 := SolidView { width: Fit height: 30 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 Label { width: Fit height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" } }
                                                        }
                                                    }
                                                }
                                            }

                                            // ---------------- 收藏 (folder tabs & items) ----------------
                                            lib_favorites := View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                padding: Inset { left: 16 right: 16 top: 14 bottom: 96 }
                                                visible: false

                                                View { width: Fill height: 34 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 22
                                                    lib_fav_tab_0 := SolidView { width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                                        lib_fav_tab_0_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "默认收藏夹" }
                                                        View { width: 28 height: 2.5 lib_fav_bar_0 := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                                    }
                                                    lib_fav_tab_1 := SolidView { width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                                        lib_fav_tab_1_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "设计灵感" }
                                                        View { width: 28 height: 2.5 lib_fav_bar_1 := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                                    }
                                                    lib_fav_tab_2 := SolidView { width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                                        lib_fav_tab_2_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "技术回看" }
                                                        View { width: 28 height: 2.5 lib_fav_bar_2 := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                                    }
                                                }

                                                lib_fav_folder_label := Label { width: Fit height: Fit margin: Inset { top: 14 bottom: 6 left: 0 right: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "默认收藏夹" }

                                                lib_fav_0 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_fav_0_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_fav_0_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_fav_0_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                lib_fav_1 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_fav_1_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_fav_1_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_fav_1_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                lib_fav_2 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_fav_2_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_fav_2_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_fav_2_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                                lib_fav_3 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_fav_3_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_fav_3_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_fav_3_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                }
                                            }

                                            // ---------------- 离线 (DASH queue + storage bar + crimson banner) ----------------
                                            lib_offline := View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                padding: Inset { left: 16 right: 16 top: 12 bottom: 96 }
                                                visible: false

                                                lib_offline_banner := SolidView { width: Fill height: 28 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #xE53935
                                                    Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_bold { font_size: 11.0 line_spacing: 1.05 } } text: "离线模式 仅展示已缓存内容" }
                                                }

                                                View { width: Fill height: Fit flow: Down margin: Inset { top: 16 left: 0 right: 0 bottom: 6 }
                                                    Label { width: Fit height: Fit margin: Inset { bottom: 6 left: 0 right: 0 top: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 11.5 } } text: "存储空间" }
                                                    lib_offline_storage_label := Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" }
                                                    View { width: Fill height: 3 flow: Right margin: Inset { top: 6 left: 0 right: 0 bottom: 0 }
                                                        SolidView { width: Fill height: 2 show_bg: true draw_bg.color: #xFFFFFF28 flow: Right
                                                            lib_offline_storage_fill := SolidView { width: 120 height: 2 show_bg: true draw_bg.color: #x1BA1E2 }
                                                        }
                                                    }
                                                }

                                                lib_offline_0 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_offline_0_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_offline_0_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_offline_0_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        lib_offline_0_state := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                    lib_offline_0_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                                lib_offline_1 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_offline_1_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_offline_1_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_offline_1_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        lib_offline_1_state := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                    lib_offline_1_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
                                                    }
                                                }
                                                lib_offline_2 := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 margin: Inset { bottom: 14 left: 0 right: 0 top: 0 }
                                                    RoundedView { width: 88 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13 draw_bg.border_radius: 4.0
                                                        lib_offline_2_cover := Image { width: Fill height: Fill fit: ImageFit.Biggest visible: false }
                                                    }
                                                    View { width: Fill height: Fit flow: Down spacing: 3
                                                        lib_offline_2_title := Label { width: Fill height: Fit draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                                        lib_offline_2_up := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                        lib_offline_2_state := Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "" }
                                                    }
                                                    lib_offline_2_delete_btn := SolidView { width: Fit height: 26 flow: Down align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                                        mod.widgets.IconCloseDown {}
                                                        Label { width: Fit height: Fit draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 } } text: "删除" }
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

                                                profile_watchlater_row := SolidView {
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
                                                        text: "稍后再看"
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "跨设备待播队列，支持一键移除与清空"
                                                    }
                                                }

                                                profile_relations_row := SolidView {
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
                                                        text: "关注与粉丝"
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "管理关注、粉丝与黑名单，直达 UP 主页"
                                                    }
                                                }

                                                profile_messages_row := SolidView {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down
                                                    spacing: 4
                                                    padding: Inset { left: 0 right: 0 top: 2 bottom: 2 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    View {
                                                        width: Fill
                                                        height: Fit
                                                        flow: Right
                                                        align: Align { x: 0.0 y: 0.5 }
                                                        spacing: 10

                                                        Label {
                                                            width: Fit
                                                            height: Fit
                                                            draw_text +: {
                                                                color: #xFFFFFF
                                                                text_style: mod.themes.lan_font_light { font_size: 22.0 line_spacing: 1.2 }
                                                            }
                                                            text: "消息中心"
                                                        }
                                                        profile_messages_unread := Label {
                                                            width: Fit
                                                            height: Fit
                                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                            draw_text +: {
                                                                color: #x1BA1E2
                                                                text_style: mod.themes.lan_font_bold { font_size: 12.0 line_spacing: 1.05 }
                                                            }
                                                            text: "0"
                                                        }
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "回复我的  收到的赞  @我  私信"
                                                    }
                                                }

                                                profile_plugins_row := SolidView {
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
                                                        text: "插件中心"
                                                    }
                                                    Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                                                        }
                                                        text: "安装、启用与管理扩展插件"
                                                    }
                                                }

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
                                                        text: "外观、播放、弹幕、下载与开发者"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Bottom flush OLED dock: live mini-video bar stacks directly above the
                            // Discover search hairline in one continuous #x000000 dock. On other pivots
                            // the mini bar sits flush to the bottom with solid #x000000 beneath (no hollow cutout).
                            search_dock_align := View {
                                width: Fill
                                height: Fill
                                flow: Down
                                align: Align { x: 0.0 y: 1.0 }
                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }

                                search_dock := SolidView {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000

                                    // Option B: live mini-video bar (collapsed playback).
                                    mini_video_bar_wrap := SolidView {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        visible: false
                                        show_bg: true
                                        draw_bg.color: #x000000
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }

                                        // 2dp #x1BA1E2 progress hairline full-bleed along the top edge.
                                        mini_progress_track := SolidView {
                                            width: Fill
                                            height: 2
                                            flow: Right
                                            show_bg: true
                                            draw_bg.color: #xFFFFFF28

                                            mini_progress_fill := SolidView {
                                                width: 60
                                                height: 2
                                                show_bg: true
                                                draw_bg.color: #x1BA1E2
                                            }
                                        }

                                        mini_bar_row := View {
                                            width: Fill
                                            height: 52
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 12 right: 10 top: 4 bottom: 4 }
                                            spacing: 10

                                            mini_thumb_box := View {
                                                width: 68
                                                height: 38
                                                flow: Overlay
                                                clip_x: true
                                                clip_y: true
                                                show_bg: true
                                                draw_bg.color: #x0A0B0D

                                                mini_cover := Image {
                                                    width: Fill
                                                    height: Fill
                                                    fit: ImageFit.Biggest
                                                    visible: false
                                                }
                                                mini_motion := mod.widgets.MiniMotionWidget {
                                                    width: Fill
                                                    height: Fill
                                                }
                                            }

                                            mini_text_col := View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                align: Align { x: 0.0 y: 0.5 }
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }

                                                mini_title_label := Label {
                                                    width: Fill
                                                    height: Fit
                                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: {
                                                        color: #xF3F5F8
                                                        text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.08 }
                                                    }
                                                    text: ""
                                                }

                                                View {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Right
                                                    align: Align { x: 0.0 y: 0.5 }
                                                    spacing: 8
                                                    margin: Inset { top: 2 left: 0 right: 0 bottom: 0 }

                                                    mini_up_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                        draw_text +: {
                                                            color: #x38BDF8
                                                            text_style: mod.themes.lan_font_medium { font_size: 11.0 line_spacing: 1.05 }
                                                        }
                                                        text: ""
                                                    }

                                                    mini_status_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                        draw_text +: {
                                                            color: #x7A808A
                                                            text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.05 }
                                                        }
                                                        text: ""
                                                    }
                                                }
                                            }

                                            mini_play_btn := SolidView {
                                                width: 32
                                                height: 32
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x00000000

                                                mini_icon_play := View { width: Fit height: Fit mod.widgets.IconPlayMini {} }
                                                mini_icon_pause := View { width: Fit height: Fit visible: false mod.widgets.IconPauseMini {} }
                                            }

                                            mini_dismiss_btn := SolidView {
                                                width: 30
                                                height: 30
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x00000000
                                                mod.widgets.IconCloseX {}
                                            }
                                        }
                                    }

                                    // Discover search rows (only shown on Discover with the dock visible).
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
                                    }

                                    // Anti-mistouch home-indicator safe buffer (solid black beneath).
                                    search_safe_bottom_pad := View {
                                        width: Fill
                                        height: 24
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

                                settings_header_title := Label {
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

                                // ---------- SETTINGS ROOT: 8 everyday categories, ZERO geek jargon ----------
                                settings_root := View {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    spacing: 18
                                    padding: Inset { left: 20 right: 20 top: 8 bottom: 28 }

                                    set_row_0 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_0_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "外观与动效" }
                                        set_row_0_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "界面过渡、动效节奏、减弱动态与字号大小" }
                                    }
                                    set_row_1 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_1_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "播放习惯" }
                                        set_row_1_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "记住播放速度、长按倍速、最小化到小窗与小窗预览" }
                                    }
                                    set_row_2 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_2_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "弹幕显示" }
                                        set_row_2_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "弹幕开关、透明度、显示区域与防挡设置" }
                                    }
                                    set_row_3 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_3_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "下载与缓存" }
                                        set_row_3_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "仅在无线网络下载、并发任务数与本地缓存空间" }
                                    }
                                    set_row_4 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_4_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "账号与隐私" }
                                        set_row_4_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "游客草稿保护与多账号推荐隔离" }
                                    }
                                    set_row_5 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_5_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "插件中心" }
                                        set_row_5_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "安装、启用与管理扩展插件" }
                                    }
                                    set_row_6 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_6_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "帮助与关于" }
                                        set_row_6_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "版本信息、使用帮助与问题反馈" }
                                    }
                                    set_row_7 := SolidView { width: Fill height: Fit flow: Down spacing: 4 padding: Inset { left: 0 right: 0 top: 2 bottom: 2 } show_bg: true new_batch: true draw_bg.color: #x00000000
                                        set_row_7_title := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "开发者" }
                                        set_row_7_sub := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "原生桥接模式、编码优先级、音画同步偏移与内核诊断" }
                                    }
                                }

                                // ---------- SETTINGS CATEGORY DETAIL ----------
                                settings_category_detail := View {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    padding: Inset { left: 20 right: 20 top: 8 bottom: 24 }
                                    visible: false

                                    set_cat_detail_title := Label { width: Fit height: Fit margin: Inset { bottom: 16 left: 0 right: 0 top: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 18.0 line_spacing: 1.2 } } text: "" }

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

                                    Label { width: Fit height: Fit margin: Inset { top: 16 bottom: 6 left: 0 right: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } } text: "关于" }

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

                                // ---------- SETTINGS DEVELOPER (all geek / engineering controls) ----------
                                settings_developer := View {
                                    width: Fill
                                    height: Fit
                                    flow: Down
                                    padding: Inset { left: 20 right: 20 top: 8 bottom: 24 }
                                    visible: false

                                    Label { width: Fit height: Fit margin: Inset { bottom: 10 left: 0 right: 0 top: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } } text: "原生硬解桥接" }
                                    View { width: Fill height: Fit flow: Right spacing: 18
                                        dev_bridge_auto := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_bridge_auto_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "自动" }
                                            View { width: 28 height: 2.5 dev_bridge_auto_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                        dev_bridge_ndk := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_bridge_ndk_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "Android NDK" }
                                            View { width: 42 height: 2.5 dev_bridge_ndk_bar := SolidView { width: 42 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                        dev_bridge_ios := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_bridge_ios_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "iOS AVPlayer" }
                                            View { width: 42 height: 2.5 dev_bridge_ios_bar := SolidView { width: 42 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                    }

                                    Label { width: Fit height: Fit margin: Inset { top: 18 bottom: 10 left: 0 right: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } } text: "编码优先级" }
                                    View { width: Fill height: Fit flow: Right spacing: 22
                                        dev_codec_av1 := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_codec_av1_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "AV1" }
                                            View { width: 24 height: 2.5 dev_codec_av1_bar := SolidView { width: 24 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                        dev_codec_hevc := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_codec_hevc_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "HEVC" }
                                            View { width: 32 height: 2.5 dev_codec_hevc_bar := SolidView { width: 32 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                        dev_codec_avc := SolidView { width: Fit height: 32 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                            dev_codec_avc_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "AVC" }
                                            View { width: 28 height: 2.5 dev_codec_avc_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                    }

                                    Label { width: Fit height: Fit margin: Inset { top: 16 bottom: 12 left: 0 right: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } } text: "音画同步毫秒偏移" }
                                    View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        dev_avsync_minus := SolidView { width: 32 height: 32 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 16.0 } } text: "-" } }
                                        dev_avsync_label := Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "0 ms" }
                                        dev_avsync_plus := SolidView { width: 32 height: 32 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x00000000 Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 16.0 } } text: "+" } }
                                    }

                                    dev_row_bt := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 18 left: 0 right: 0 bottom: 8 }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "蓝牙断连 3 秒软挂起" }
                                            Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "音频路由断开后保留 3 秒续播窗口" }
                                        }
                                        dev_toggle_bt := mod.widgets.WpToggle {}
                                    }

                                    dev_row_zig := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "zig-core 引擎状态" }
                                            dev_zig_status := Label { width: Fill height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" }
                                        }
                                    }

                                    dev_row_account := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 8 left: 0 right: 0 bottom: 8 }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "多账号用途路由" }
                                            dev_account_diag := Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "" }
                                        }
                                        dev_sha256_label := Label { width: Fit height: Fit align: Align { x: 1.0 y: 0.5 } padding: Inset { left: 0 right: 8 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "SHA-256 隔离" }
                                    }

                                    Label { width: Fit height: Fit margin: Inset { top: 18 bottom: 8 left: 0 right: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 } } text: "进阶能力（Slices 9-10）" }

                                    dev_row_sponsor := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000 padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "SponsorBlock 跳过片段" }
                                            Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "自动标记恰饭、推广与片头片尾时间段" }
                                        }
                                        dev_toggle_sponsor := mod.widgets.WpToggle {}
                                    }

                                    dev_row_ai := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000 padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "AI 视频总结" }
                                            Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "读取官方 AI 摘要与章节要点" }
                                        }
                                        dev_toggle_ai := mod.widgets.WpToggle {}
                                    }

                                    dev_row_dlna := SolidView { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16 show_bg: true new_batch: true draw_bg.color: #x00000000 padding: Inset { left: 0 right: 0 top: 6 bottom: 6 }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            Label { width: Fit height: Fit draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 } } text: "DLNA 投屏发现与 WebDAV" }
                                            Label { width: Fill height: Fit draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 } } text: "SSDP 局域网发现  AES-256-GCM LANBK1 备份" }
                                        }
                                        Label { width: Fit height: Fit padding: Inset { left: 0 right: 6 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 } } text: "探测" }
                                    }

                                    Label { width: Fill height: Fit margin: Inset { top: 4 bottom: 4 left: 0 right: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.3 } } text: "Anime4K 着色预设、手柄按键映射、PiP 与直播 WS 30s 心跳已就绪（Android/iOS 原生能力）" }

                                    dev_save_btn := SolidView { width: Fit height: 34 align: Align { x: 0.0 y: 0.5 } padding: Inset { left: 0 right: 12 top: 0 bottom: 0 } show_bg: true new_batch: true draw_bg.color: #x00000000 margin: Inset { top: 10 left: 0 right: 0 bottom: 0 }
                                        Label { width: Fit height: Fit draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 } } text: "保存开发者设置" }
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

                                            p_up_tap := SolidView {
                                                width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                                show_bg: true draw_bg.color: #x00000000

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
                                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.0 } }
                                                        text: "UP 主  点击查看主页"
                                                    }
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

                                        l2_open_report_btn := SolidView {
                                            width: Fit height: 32 align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 12 top: 0 bottom: 0 }
                                            show_bg: true draw_bg.color: #x00000000
                                            Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } } text: "反馈与屏蔽 UP 主" }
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

                        // ==================== PLAYER COIN SHEET ====================
                        player_coin_sheet := View {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            visible: false

                            coin_sheet_backdrop := SolidView {
                                width: Fill height: Fill
                                show_bg: true
                                draw_bg.color: #x000000A8
                            }

                            View {
                                width: Fill height: Fill flow: Down align: Align { x: 0.0 y: 1.0 }

                                SolidView {
                                    width: Fill height: Fit flow: Down
                                    show_bg: true new_batch: true draw_bg.color: #x0A0B0D

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 18 right: 18 top: 14 bottom: 18 }
                                        spacing: 14

                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 20.0 line_spacing: 1.05 } }
                                                text: "投币支持 UP 主"
                                            }
                                            coin_close_btn := SolidView {
                                                width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconCloseDown {}
                                            }
                                        }

                                        View {
                                            width: Fill height: Fit flow: Right spacing: 24

                                            coin_opt_1 := SolidView {
                                                width: Fit height: 42 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 6
                                                show_bg: true draw_bg.color: #x00000000
                                                coin_opt_1_label := Label {
                                                    width: Fit height: Fit
                                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_light { font_size: 20.0 line_spacing: 1.05 } }
                                                    text: "1 枚硬币"
                                                }
                                                View { width: 52 height: 2.5 coin_opt_1_bar := SolidView { width: 52 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                            }

                                            coin_opt_2 := SolidView {
                                                width: Fit height: 42 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 6
                                                show_bg: true draw_bg.color: #x00000000
                                                coin_opt_2_label := Label {
                                                    width: Fit height: Fit
                                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                    draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_light { font_size: 20.0 line_spacing: 1.05 } }
                                                    text: "2 枚硬币"
                                                }
                                                View { width: 52 height: 2.5 coin_opt_2_bar := SolidView { width: 52 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                            }
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        coin_like_row := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 4 bottom: 4 }
                                            show_bg: true draw_bg.color: #x00000000
                                            Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 line_spacing: 1.1 } }
                                                text: "同时点赞"
                                            }
                                            coin_like_toggle := mod.widgets.WpToggle {}
                                        }

                                        coin_confirm_btn := SolidView {
                                            width: Fill height: 42 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x1BA1E2
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.5 line_spacing: 1.05 } }
                                                text: "确认投币"
                                            }
                                        }
                                    }

                                    coin_safe_bottom := View { width: Fill height: 0 }
                                }
                            }
                        }

                        // ==================== PLAYER FAVORITES FOLDER SHEET ====================
                        player_fav_sheet := View {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            visible: false

                            fav_sheet_backdrop := SolidView {
                                width: Fill height: Fill
                                show_bg: true
                                draw_bg.color: #x000000A8
                            }

                            View {
                                width: Fill height: Fill flow: Down align: Align { x: 0.0 y: 1.0 }

                                SolidView {
                                    width: Fill height: Fit flow: Down
                                    show_bg: true new_batch: true draw_bg.color: #x0A0B0D

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 18 right: 18 top: 14 bottom: 18 }
                                        spacing: 12

                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 20.0 line_spacing: 1.05 } }
                                                text: "添加到收藏夹"
                                            }
                                            fav_close_btn := SolidView {
                                                width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconCloseDown {}
                                            }
                                        }

                                        fav_folder_0 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 6 bottom: 6 }
                                            show_bg: true draw_bg.color: #x00000000
                                            fav_folder_0_label := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 line_spacing: 1.1 } } text: "默认收藏夹" }
                                            fav_folder_0_toggle := mod.widgets.WpToggle {}
                                        }

                                        fav_folder_1 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 6 bottom: 6 }
                                            show_bg: true draw_bg.color: #x00000000
                                            fav_folder_1_label := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 line_spacing: 1.1 } } text: "设计灵感" }
                                            fav_folder_1_toggle := mod.widgets.WpToggle {}
                                        }

                                        fav_folder_2 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 0 right: 0 top: 6 bottom: 6 }
                                            show_bg: true draw_bg.color: #x00000000
                                            fav_folder_2_label := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 15.0 line_spacing: 1.1 } } text: "技术回看" }
                                            fav_folder_2_toggle := mod.widgets.WpToggle {}
                                        }

                                        fav_confirm_btn := SolidView {
                                            width: Fill height: 42 align: Align { x: 0.5 y: 0.5 }
                                            margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                                            show_bg: true new_batch: true draw_bg.color: #x1BA1E2
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.5 line_spacing: 1.05 } }
                                                text: "保存收藏"
                                            }
                                        }
                                    }

                                    fav_safe_bottom := View { width: Fill height: 0 }
                                }
                            }
                        }

                        // ==================== PLAYER REPORT / BLOCK SHEET ====================
                        player_report_sheet := View {
                            width: Fill
                            height: Fill
                            flow: Overlay
                            visible: false

                            report_sheet_backdrop := SolidView {
                                width: Fill height: Fill
                                show_bg: true
                                draw_bg.color: #x000000A8
                            }

                            View {
                                width: Fill height: Fill flow: Down align: Align { x: 0.0 y: 1.0 }

                                SolidView {
                                    width: Fill height: Fit flow: Down
                                    show_bg: true new_batch: true draw_bg.color: #x0A0B0D

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x242830 }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        padding: Inset { left: 18 right: 18 top: 14 bottom: 18 }
                                        spacing: 12

                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                            Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 20.0 line_spacing: 1.05 } }
                                                text: "反馈与屏蔽"
                                            }
                                            report_close_btn := SolidView {
                                                width: 36 height: 36 align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                mod.widgets.IconCloseDown {}
                                            }
                                        }

                                        report_reason_0 := SolidView {
                                            width: Fill height: 34 align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            report_reason_0_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.5 line_spacing: 1.05 } } text: "标题党或封面不符" }
                                        }

                                        report_reason_1 := SolidView {
                                            width: Fill height: 34 align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            report_reason_1_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.05 } } text: "违法违规或低俗信息" }
                                        }

                                        report_reason_2 := SolidView {
                                            width: Fill height: 34 align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            report_reason_2_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.05 } } text: "搬运侵权或未经授权" }
                                        }

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                        report_block_up_btn := SolidView {
                                            width: Fill height: 40 align: Align { x: 0.0 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xE53935 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } }
                                                text: "屏蔽此 UP 主并提交反馈"
                                            }
                                        }
                                    }

                                    report_safe_bottom := View { width: Fill height: 0 }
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
                                padding: Inset { left: 18 right: 18 top: 10 bottom: 48 }
                                spacing: 14

                                // 12A guest draft preservation notice.
                                login_draft_banner := SolidView {
                                    width: Fill height: Fit flow: Down visible: false
                                    show_bg: true new_batch: true draw_bg.color: #x0D141B

                                    View {
                                        width: Fill height: Fit
                                        padding: Inset { left: 12 right: 12 top: 8 bottom: 8 }
                                        login_draft_label := Label {
                                            width: Fill height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.25 } }
                                            text: "已保留游客态草稿，登录后自动恢复发送"
                                        }
                                    }
                                    SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                }

                                login_intent_note_wrap := View {
                                    width: Fill height: Fit flow: Down visible: false
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 4 }

                                    login_intent_note := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.3 } }
                                        text: ""
                                    }
                                    SolidView { width: Fill height: 1 margin: Inset { top: 6 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x1BA1E2 }
                                }

                                // BiliPai 6-method frameless WP 3-tab strip.
                                View {
                                    width: Fill height: 36 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 22

                                    login_tab_qr := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000
                                        login_tab_qr_label := Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "扫码登录"
                                        }
                                        View { width: 44 height: 2.5 login_tab_qr_bar := SolidView { width: 44 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                    }

                                    login_tab_sms := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000
                                        login_tab_sms_label := Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "短信登录"
                                        }
                                        View { width: 44 height: 2.5 login_tab_sms_bar := SolidView { width: 44 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                    }

                                    login_tab_pwd := SolidView {
                                        width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                        show_bg: true draw_bg.color: #x00000000
                                        login_tab_pwd_label := Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "密码与凭据"
                                        }
                                        View { width: 52 height: 2.5 login_tab_pwd_bar := SolidView { width: 52 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                    }
                                }

                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                // ---------------- TAB 1: QR (4 SUB-MODES) ----------------
                                login_pane_qr := View {
                                    width: Fill height: Fit flow: Down spacing: 12

                                    View {
                                        width: Fill height: Fit flow: Right spacing: 14
                                        login_qr_mode_hd := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            login_qr_mode_hd_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 line_spacing: 1.05 } } text: "HD 解锁 4K" }
                                        }
                                        login_qr_mode_web := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            login_qr_mode_web_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } } text: "Web 扫码" }
                                        }
                                        login_qr_mode_scan := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            login_qr_mode_scan_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } } text: "授权他端" }
                                        }
                                        login_qr_mode_transfer := SolidView {
                                            width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x00000000
                                            login_qr_mode_transfer_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } } text: "加密迁移" }
                                        }
                                    }

                                    login_qr_hint := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_light { font_size: 13.0 line_spacing: 1.45 } }
                                        text: "默认使用 Android HD 扫码凭据以解锁 4K 与 HDR 画质，会话仅在本机内存隔离"
                                    }

                                    View {
                                        width: Fill height: Fit flow: Right spacing: 20

                                        login_qr_btn := SolidView {
                                            width: Fit height: Fit padding: Inset { left: 0 right: 8 top: 6 bottom: 6 }
                                            show_bg: true draw_bg.color: #x00000000
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } }
                                                text: "获取扫码凭据"
                                            }
                                        }

                                        login_qr_poll_btn := SolidView {
                                            width: Fit height: Fit padding: Inset { left: 0 right: 8 top: 6 bottom: 6 }
                                            show_bg: true draw_bg.color: #x00000000
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } }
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
                                            width: 192
                                            height: 192
                                        }
                                    }

                                    login_qr_status := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.4 } }
                                        text: "尚未发起扫码登录"
                                    }

                                    login_qr_url := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x575C66 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.4 } }
                                        text: ""
                                    }
                                }

                                // ---------------- TAB 2: SMS + USER-VISIBLE CAPTCHA ----------------
                                login_pane_sms := View {
                                    width: Fill height: Fit flow: Down spacing: 14 visible: false

                                    Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_light { font_size: 13.0 line_spacing: 1.4 } }
                                        text: "通过短信验证码登录，如需人机验证将拉起系统可见验证窗口"
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        View {
                                            width: Fill height: 36 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 10
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } }
                                                text: "+86"
                                            }
                                            login_sms_phone_input := TextInput {
                                                width: Fill
                                                height: 36
                                                empty_text: "输入手机号码"
                                                draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 14.0 } }
                                            }
                                        }
                                        SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                    }

                                    login_sms_captcha_btn := SolidView {
                                        width: Fit height: 36 align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 0 right: 12 top: 0 bottom: 0 }
                                        show_bg: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "打开系统验证完成极验滑块"
                                        }
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        login_sms_code_input := TextInput {
                                            width: Fill
                                            height: 36
                                            empty_text: "输入 6 位短信验证码"
                                            draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 14.0 } }
                                        }
                                        SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x575D68 }
                                    }

                                    login_sms_submit_btn := SolidView {
                                        width: Fill height: 42 align: Align { x: 0.5 y: 0.5 }
                                        show_bg: true new_batch: true draw_bg.color: #x1BA1E2
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } }
                                            text: "验证并登录"
                                        }
                                    }

                                    login_sms_status := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.3 } }
                                        text: "尚未发送验证码"
                                    }
                                }

                                // ---------------- TAB 3: PASSWORD & COOKIE ----------------
                                login_pane_pwd := View {
                                    width: Fill height: Fit flow: Down spacing: 14 visible: false

                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 line_spacing: 1.05 } }
                                        text: "账号密码登录"
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        login_pwd_user_input := TextInput {
                                            width: Fill
                                            height: 36
                                            empty_text: "手机号或邮箱账号"
                                            draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 13.5 } }
                                        }
                                        SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                    }

                                    View {
                                        width: Fill height: Fit flow: Down
                                        login_pwd_pass_input := TextInput {
                                            width: Fill
                                            height: 36
                                            empty_text: "输入登录密码（RSA 公钥加密）"
                                            draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 13.5 } }
                                        }
                                        SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x575D68 }
                                    }

                                    login_pwd_submit_btn := SolidView {
                                        width: Fill height: 40 align: Align { x: 0.5 y: 0.5 }
                                        show_bg: true new_batch: true draw_bg.color: #x1BA1E2
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } }
                                            text: "加密登录"
                                        }
                                    }

                                    login_safecenter_notice := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.35 } }
                                        text: "若触发安全中心二次核验，请使用系统验证页完成确认"
                                    }

                                    SolidView { width: Fill height: 1 margin: Inset { top: 4 bottom: 4 left: 0 right: 0 } show_bg: true draw_bg.color: #x242830 }

                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 line_spacing: 1.05 } }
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
                                        show_bg: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } }
                                            text: "验证并导入凭据"
                                        }
                                    }
                                }

                                login_error_label := Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xE57373 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.4 } }
                                    text: ""
                                }
                            }
                        }

                        login_safe_bottom := View { width: Fill height: 0 }
                    }

                    // ==================== LAYER 5B: MESSAGES CENTER (3D TURNSTILE) ====================
                    messages_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        messages_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            messages_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                messages_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 28.0 line_spacing: 1.05 } }
                                    text: "消息中心"
                                }

                                messages_mark_read_btn := SolidView {
                                    width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                    padding: Inset { left: 8 right: 4 top: 0 bottom: 0 }
                                    show_bg: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } }
                                        text: "全部已读"
                                    }
                                }
                            }

                            View {
                                width: Fill height: 36 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 16 right: 16 top: 0 bottom: 0 } spacing: 20

                                msg_tab_reply := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                    show_bg: true draw_bg.color: #x00000000
                                    msg_tab_reply_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "回复我的" }
                                    View { width: 42 height: 2.5 msg_tab_reply_bar := SolidView { width: 42 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                                msg_tab_like := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                    show_bg: true draw_bg.color: #x00000000
                                    msg_tab_like_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "收到的赞" }
                                    View { width: 42 height: 2.5 msg_tab_like_bar := SolidView { width: 42 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                                msg_tab_at := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                    show_bg: true draw_bg.color: #x00000000
                                    msg_tab_at_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "@我" }
                                    View { width: 24 height: 2.5 msg_tab_at_bar := SolidView { width: 24 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                                msg_tab_dm := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                    show_bg: true draw_bg.color: #x00000000
                                    msg_tab_dm_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.05 } } text: "私信" }
                                    View { width: 28 height: 2.5 msg_tab_dm_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down

                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 16 right: 16 top: 12 bottom: 32 }
                                    spacing: 16

                                    msg_row_0 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 38 height: 38 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x0D0F13
                                            msg_row_0_avatar := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "M" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8
                                                msg_row_0_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "" }
                                                msg_row_0_badge := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_bold { font_size: 11.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            msg_row_0_summary := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                            msg_row_0_target := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                    }

                                    msg_row_1 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 38 height: 38 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x0D0F13
                                            msg_row_1_avatar := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "M" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8
                                                msg_row_1_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "" }
                                                msg_row_1_badge := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_bold { font_size: 11.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            msg_row_1_summary := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                            msg_row_1_target := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                    }

                                    msg_row_2 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 38 height: 38 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x0D0F13
                                            msg_row_2_avatar := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "M" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8
                                                msg_row_2_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "" }
                                                msg_row_2_badge := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_bold { font_size: 11.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            msg_row_2_summary := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                            msg_row_2_target := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                    }

                                    msg_row_3 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.0 } spacing: 12 visible: false
                                        show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 38 height: 38 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x0D0F13
                                            msg_row_3_avatar := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "M" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8
                                                msg_row_3_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "" }
                                                msg_row_3_badge := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_bold { font_size: 11.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            msg_row_3_summary := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.3 } } text: "" }
                                            msg_row_3_target := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                    }
                                }
                            }

                            messages_safe_bottom := View { width: Fill height: 0 }
                        }
                    }

                    // ==================== LAYER 5C: PRIVATE MESSAGE THREAD (3D TURNSTILE) ====================
                    dm_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        dm_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            dm_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                dm_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                dm_peer_title := Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 22.0 line_spacing: 1.05 } }
                                    text: "私信会话"
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down

                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 16 right: 16 top: 16 bottom: 24 }
                                    spacing: 18

                                    dm_msg_0 := View {
                                        width: Fill height: Fit flow: Down spacing: 4
                                        dm_msg_0_sender := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        dm_msg_0_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.45 } } text: "" }
                                    }

                                    dm_msg_1 := View {
                                        width: Fill height: Fit flow: Down spacing: 4
                                        dm_msg_1_sender := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        dm_msg_1_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.45 } } text: "" }
                                    }

                                    dm_msg_2 := View {
                                        width: Fill height: Fit flow: Down spacing: 4 visible: false
                                        dm_msg_2_sender := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        dm_msg_2_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.45 } } text: "" }
                                    }

                                    dm_msg_3 := View {
                                        width: Fill height: Fit flow: Down spacing: 4 visible: false
                                        dm_msg_3_sender := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        dm_msg_3_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.45 } } text: "" }
                                    }
                                }
                            }

                            SolidView {
                                width: Fill height: Fit flow: Down
                                show_bg: true new_batch: true draw_bg.color: #x000000

                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                View {
                                    width: Fill height: 46 flow: Right align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 16 right: 12 top: 0 bottom: 0 } spacing: 10

                                    dm_input := TextInput {
                                        width: Fill height: 34
                                        empty_text: "输入私信内容"
                                        draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 14.0 } }
                                    }

                                    dm_send_btn := SolidView {
                                        width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 8 right: 4 top: 0 bottom: 0 }
                                        show_bg: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "发送"
                                        }
                                    }
                                }

                                SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                dm_safe_bottom := View { width: Fill height: 0 }
                            }
                        }
                    }

                    // ==================== LAYER 5D: LIVE ROOM (3D TURNSTILE) ====================
                    live_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        live_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            live_safe_top := SolidView { width: Fill height: 0 show_bg: true draw_bg.color: #x000000 }

                            // Pure-black 16:9 live stage with crimson LIVE dot + Zig Brotli WS badge + outlined danmaku.
                            live_stage := SolidView {
                                width: Fill height: 220 flow: Overlay clip_x: true clip_y: true
                                show_bg: true new_batch: true draw_bg.color: #x000000

                                live_cover_img := Image {
                                    width: Fill height: Fill fit: ImageFit.Biggest visible: false
                                }

                                // Top overlay bar.
                                View {
                                    width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 4 right: 12 top: 4 bottom: 4 } spacing: 6

                                    live_back_btn := SolidView {
                                        width: 40 height: 40 align: Align { x: 0.5 y: 0.5 }
                                        show_bg: true draw_bg.color: #x00000066
                                        mod.widgets.IconBack {}
                                    }

                                    live_title_label := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                        text: "纯黑 OLED 排版实时演示"
                                    }

                                    live_audio_btn := SolidView {
                                        width: Fit height: 28 align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                        show_bg: true draw_bg.color: #x00000099
                                        live_audio_label := Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 line_spacing: 1.05 } }
                                            text: "听直播"
                                        }
                                    }
                                }

                                // Outlined live danmaku overlay layer.
                                View {
                                    width: Fill height: Fill flow: Overlay

                                    View {
                                        width: Fit height: Fit flow: Overlay margin: Inset { left: 26 top: 58 right: 0 bottom: 0 }
                                        live_dm_0_shadow := Label { width: Fit height: Fit margin: Inset { left: 1 top: 1 right: 0 bottom: 0 } padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "这波排版很稳" }
                                        live_dm_0 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "这波排版很稳" }
                                    }
                                    View {
                                        width: Fit height: Fit flow: Overlay margin: Inset { left: 158 top: 86 right: 0 bottom: 0 }
                                        live_dm_1_shadow := Label { width: Fit height: Fit margin: Inset { left: 1 top: 1 right: 0 bottom: 0 } padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "纯黑 OLED 质感拉满" }
                                        live_dm_1 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "纯黑 OLED 质感拉满" }
                                    }
                                    View {
                                        width: Fit height: Fit flow: Overlay margin: Inset { left: 48 top: 118 right: 0 bottom: 0 }
                                        live_dm_2_shadow := Label { width: Fit height: Fit margin: Inset { left: 1 top: 1 right: 0 bottom: 0 } padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "Brotli 解压真快" }
                                        live_dm_2 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "Brotli 解压真快" }
                                    }
                                    View {
                                        width: Fit height: Fit flow: Overlay margin: Inset { left: 184 top: 146 right: 0 bottom: 0 }
                                        live_dm_3_shadow := Label { width: Fit height: Fit margin: Inset { left: 1 top: 1 right: 0 bottom: 0 } padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x000000DD text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "听直播模式已就绪" }
                                        live_dm_3 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "听直播模式已就绪" }
                                    }
                                }

                                // Bottom status strip on stage: crimson LIVE badge + popularity + Brotli WS badge.
                                View {
                                    width: Fill height: Fill flow: Down align: Align { x: 0.0 y: 1.0 }
                                    View {
                                        width: Fill height: 30 flow: Right align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 12 right: 12 top: 0 bottom: 4 } spacing: 8

                                        SolidView {
                                            width: Fit height: 18 flow: Right align: Align { x: 0.5 y: 0.5 }
                                            padding: Inset { left: 6 right: 6 top: 0 bottom: 0 } spacing: 4
                                            show_bg: true draw_bg.color: #xE53935
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_bold { font_size: 10.0 line_spacing: 1.05 } }
                                                text: "LIVE"
                                            }
                                        }

                                        live_pop_label := Label {
                                            width: Fill height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } }
                                            text: "1.2万人气"
                                        }

                                        live_brotli_badge := Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_medium { font_size: 10.5 line_spacing: 1.05 } }
                                            text: "Brotli WS 42 帧"
                                        }
                                    }
                                    SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #xE53935 }
                                }
                            }

                            // UP host metadata row (clickable -> opens UP space).
                            live_up_row := SolidView {
                                width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 16 right: 16 top: 12 bottom: 12 } spacing: 10
                                show_bg: true draw_bg.color: #x00000000
                                SolidView {
                                    width: 34 height: 34 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x0D0F13
                                    Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "岚" }
                                }
                                View {
                                    width: Fill height: Fit flow: Down spacing: 2
                                    live_up_name := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } } text: "岚客户端实验室" }
                                    live_area_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "分区 设计分享  点击进入主页" }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down

                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 16 right: 16 top: 12 bottom: 20 }
                                    spacing: 12

                                    live_chat_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                    live_chat_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                    live_chat_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                    live_chat_3 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                }
                            }

                            SolidView {
                                width: Fill height: Fit flow: Down
                                show_bg: true new_batch: true draw_bg.color: #x000000

                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                View {
                                    width: Fill height: 46 flow: Right align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 16 right: 12 top: 0 bottom: 0 } spacing: 10

                                    live_chat_input := TextInput {
                                        width: Fill height: 34
                                        empty_text: "发条弹幕参与直播互动"
                                        draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 14.0 } }
                                    }

                                    live_chat_send_btn := SolidView {
                                        width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 8 right: 4 top: 0 bottom: 0 }
                                        show_bg: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "发送"
                                        }
                                    }
                                }

                                SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                live_safe_bottom := View { width: Fill height: 0 }
                            }
                        }
                    }

                    // ==================== LAYER 5E: BPX PLUGIN CENTER (3D TURNSTILE) ====================
                    plugins_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        plugins_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            plugins_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                plugins_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 28.0 line_spacing: 1.05 } }
                                    text: "插件中心"
                                }

                                plugins_install_samples_btn := SolidView {
                                    width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                    padding: Inset { left: 8 right: 4 top: 0 bottom: 0 }
                                    show_bg: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } }
                                        text: "载入示例"
                                    }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down

                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 18 right: 18 top: 14 bottom: 24 }
                                    spacing: 18

                                    plugins_status_label := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.0 line_spacing: 1.3 } }
                                        text: "纯 Rust BPX 沙箱运行时 无 JIT"
                                    }

                                    plugin_row_0 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            plugin_name_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.5 line_spacing: 1.15 } } text: "" }
                                            plugin_meta_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            plugin_inspect_0 := SolidView {
                                                width: Fit height: 24 align: Align { x: 0.0 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "查看源码" }
                                            }
                                        }
                                        plugin_toggle_0 := mod.widgets.WpToggle {}
                                    }

                                    plugin_row_1 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            plugin_name_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.5 line_spacing: 1.15 } } text: "" }
                                            plugin_meta_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            plugin_inspect_1 := SolidView {
                                                width: Fit height: 24 align: Align { x: 0.0 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "查看源码" }
                                            }
                                        }
                                        plugin_toggle_1 := mod.widgets.WpToggle {}
                                    }

                                    plugin_row_2 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            plugin_name_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.5 line_spacing: 1.15 } } text: "" }
                                            plugin_meta_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            plugin_inspect_2 := SolidView {
                                                width: Fit height: 24 align: Align { x: 0.0 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "查看源码" }
                                            }
                                        }
                                        plugin_toggle_2 := mod.widgets.WpToggle {}
                                    }

                                    plugin_row_3 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                        show_bg: true draw_bg.color: #x00000000
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            plugin_name_3 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 17.5 line_spacing: 1.15 } } text: "" }
                                            plugin_meta_3 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            plugin_inspect_3 := SolidView {
                                                width: Fit height: 24 align: Align { x: 0.0 y: 0.5 }
                                                show_bg: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x38BDF8 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "查看源码" }
                                            }
                                        }
                                        plugin_toggle_3 := mod.widgets.WpToggle {}
                                    }

                                    // Expandable raw source inspection panel.
                                    plugin_source_panel := SolidView {
                                        width: Fill height: Fit flow: Down visible: false
                                        show_bg: true new_batch: true draw_bg.color: #x0A0B0D

                                        SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1BA1E2 }

                                        View {
                                            width: Fill height: Fit flow: Down
                                            padding: Inset { left: 12 right: 12 top: 10 bottom: 12 } spacing: 8

                                            View {
                                                width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 }
                                                plugin_source_title := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.0 line_spacing: 1.05 } } text: "源码审查" }
                                                plugin_source_close_btn := SolidView {
                                                    width: Fit height: 24 align: Align { x: 0.5 y: 0.5 }
                                                    show_bg: true draw_bg.color: #x00000000
                                                    Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "收起" }
                                                }
                                            }

                                            plugin_source_label := Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.35 } }
                                                text: ""
                                            }
                                        }
                                    }
                                }
                            }

                            SolidView {
                                width: Fill height: Fit flow: Down
                                show_bg: true new_batch: true draw_bg.color: #x000000

                                SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                View {
                                    width: Fill height: 46 flow: Right align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 16 right: 12 top: 0 bottom: 0 } spacing: 10

                                    plugin_import_input := TextInput {
                                        width: Fill height: 34
                                        empty_text: "粘贴 .bpx.json 内容或插件地址导入"
                                        draw_bg +: { pixel: fn() { return vec4(0.0 0.0 0.0 0.0) } }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 13.0 } }
                                    }

                                    plugin_import_btn := SolidView {
                                        width: Fit height: 32 align: Align { x: 0.5 y: 0.5 }
                                        padding: Inset { left: 8 right: 4 top: 0 bottom: 0 }
                                        show_bg: true draw_bg.color: #x00000000
                                        Label {
                                            width: Fit height: Fit
                                            padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                            draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.5 line_spacing: 1.05 } }
                                            text: "导入"
                                        }
                                    }
                                }

                                SolidView { width: Fill height: 1.5 show_bg: true draw_bg.color: #x1BA1E2 }
                                plugins_safe_bottom := View { width: Fill height: 0 }
                            }
                        }
                    }

                    // ==================== SLICE 7: UP 主个人主页 (SPACE) ====================
                    space_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        space_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            space_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                space_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 28.0 line_spacing: 1.05 } }
                                    text: "UP 主空间"
                                }

                                space_live_badge := SolidView {
                                    width: Fit height: 22 align: Align { x: 0.5 y: 0.5 }
                                    padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                    show_bg: true draw_bg.color: #xE53935
                                    visible: false
                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 11.0 line_spacing: 1.05 } }
                                        text: "LIVE 直播中"
                                    }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down

                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 18 right: 18 top: 16 bottom: 24 }
                                    spacing: 14

                                    // Hero identity band.
                                    View {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 14

                                        SolidView {
                                            width: 58 height: 58 align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true new_batch: true draw_bg.color: #x0D0F13
                                            space_avatar_initial := Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_extralight { font_size: 26.0 line_spacing: 1.05 } }
                                                text: "岚"
                                            }
                                        }

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 4
                                            space_name_label := Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 20.0 line_spacing: 1.1 } }
                                                text: "岚客户端实验室"
                                            }
                                            space_meta_label := Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } }
                                                text: "LV6  UID 10248096"
                                            }
                                            space_official_label := Label {
                                                width: Fill height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } }
                                                text: ""
                                            }
                                        }
                                    }

                                    space_sign_label := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x9EA4AE text_style: mod.themes.lan_font_light { font_size: 12.5 line_spacing: 1.4 } }
                                        text: ""
                                    }

                                    // Stats + Follow / DM action strip.
                                    View {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 18

                                        View {
                                            width: Fit height: Fit flow: Down spacing: 2
                                            space_follower_val := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "0" }
                                            Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.05 } } text: "粉丝" }
                                        }

                                        View {
                                            width: Fit height: Fit flow: Down spacing: 2
                                            space_following_val := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "0" }
                                            Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.05 } } text: "关注" }
                                        }

                                        View {
                                            width: Fill height: Fit flow: Down spacing: 2
                                            space_archive_val := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "0" }
                                            Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.0 line_spacing: 1.05 } } text: "投稿" }
                                        }

                                        space_follow_btn := SolidView {
                                            width: Fit height: 32 padding: Inset { left: 14 right: 14 top: 0 bottom: 0 }
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x1BA1E2
                                            space_follow_label := Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #x000000 text_style: mod.themes.lan_font_medium { font_size: 12.5 line_spacing: 1.05 } }
                                                text: "已关注"
                                            }
                                        }

                                        space_dm_btn := SolidView {
                                            width: Fit height: 32 padding: Inset { left: 12 right: 12 top: 0 bottom: 0 }
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true draw_bg.color: #x14171D
                                            Label {
                                                width: Fit height: Fit
                                                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } }
                                                text: "私信"
                                            }
                                        }
                                    }

                                    SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                                    // 3 Metro Pivot Tabs: 投稿 / 动态 / 合集.
                                    View {
                                        width: Fill height: 36 flow: Right align: Align { x: 0.0 y: 1.0 } spacing: 24

                                        space_tab_archives := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            space_tab_archives_on := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "投稿" } }
                                            space_tab_archives_off := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "投稿" } }
                                            View { width: 28 height: 2.5 space_tab_archives_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }

                                        space_tab_dynamics := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            space_tab_dynamics_on := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "动态" } }
                                            space_tab_dynamics_off := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "动态" } }
                                            View { width: 28 height: 2.5 space_tab_dynamics_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }

                                        space_tab_seasons := SolidView {
                                            width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5
                                            show_bg: true draw_bg.color: #x00000000
                                            space_tab_seasons_on := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "合集" } }
                                            space_tab_seasons_off := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "合集" } }
                                            View { width: 28 height: 2.5 space_tab_seasons_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                        }
                                    }

                                    space_status_label := Label {
                                        width: Fill height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } }
                                        text: ""
                                        visible: false
                                    }

                                    // ---------- TAB 1: 投稿 (sort + keyword search + archives) ----------
                                    space_archives_panel := View {
                                        width: Fill height: Fit flow: Down spacing: 14

                                        View {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 16
                                            space_sort_pubdate := SolidView {
                                                width: Fit height: 26 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                space_sort_pubdate_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 line_spacing: 1.05 } } text: "最新发布" }
                                            }
                                            space_sort_click := SolidView {
                                                width: Fit height: 26 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                space_sort_click_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } } text: "最多播放" }
                                            }
                                            space_sort_stow := SolidView {
                                                width: Fit height: 26 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                space_sort_stow_label := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } } text: "最多收藏" }
                                            }
                                        }

                                        View {
                                            width: Fill height: 34 flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 8
                                            space_search_input := TextInput {
                                                width: Fill height: 32
                                                padding: Inset { left: 8 right: 8 top: 6 bottom: 6 }
                                                empty_text: "搜索该 UP 主投稿"
                                                draw_bg +: { pixel: fn() { return vec4(0.06 0.07 0.09 1.0) } }
                                                draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_light { font_size: 12.5 } }
                                            }
                                            space_search_btn := SolidView {
                                                width: Fit height: 32 padding: Inset { left: 12 right: 12 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                                Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 12.5 line_spacing: 1.05 } } text: "搜索" }
                                            }
                                        }

                                        space_arc_0 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                            SolidView { width: 108 height: 62 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_arc_0_dur := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 4
                                                space_arc_0_title := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                                space_arc_0_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            }
                                        }
                                        space_arc_1 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                            SolidView { width: 108 height: 62 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_arc_1_dur := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 4
                                                space_arc_1_title := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                                space_arc_1_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            }
                                        }
                                        space_arc_2 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                            SolidView { width: 108 height: 62 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_arc_2_dur := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 4
                                                space_arc_2_title := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                                space_arc_2_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            }
                                        }
                                        space_arc_3 := SolidView {
                                            width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                            SolidView { width: 108 height: 62 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_arc_3_dur := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 4
                                                space_arc_3_title := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                                space_arc_3_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            }
                                        }
                                    }

                                    // ---------- TAB 2: 动态 ----------
                                    space_dynamics_panel := View {
                                        width: Fill height: Fit flow: Down spacing: 16 visible: false

                                        space_dyn_0 := View { width: Fill height: Fit flow: Down spacing: 4
                                            space_dyn_0_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            space_dyn_0_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                            SolidView { width: Fill height: 1 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x1F232B }
                                        }
                                        space_dyn_1 := View { width: Fill height: Fit flow: Down spacing: 4
                                            space_dyn_1_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            space_dyn_1_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                            SolidView { width: Fill height: 1 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x1F232B }
                                        }
                                        space_dyn_2 := View { width: Fill height: Fit flow: Down spacing: 4
                                            space_dyn_2_meta := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                            space_dyn_2_text := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xF3F5F8 text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.35 } } text: "" }
                                            SolidView { width: Fill height: 1 margin: Inset { top: 8 left: 0 right: 0 bottom: 0 } show_bg: true draw_bg.color: #x1F232B }
                                        }
                                    }

                                    // ---------- TAB 3: 合集 ----------
                                    space_seasons_panel := View {
                                        width: Fill height: Fit flow: Down spacing: 14 visible: false

                                        space_sea_0 := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                            SolidView { width: 56 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_sea_0_cnt := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 3
                                                space_sea_0_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.15 } } text: "" }
                                                space_sea_0_desc := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            }
                                        }
                                        space_sea_1 := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                            SolidView { width: 56 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_sea_1_cnt := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 3
                                                space_sea_1_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.15 } } text: "" }
                                                space_sea_1_desc := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            }
                                        }
                                        space_sea_2 := View { width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12
                                            SolidView { width: 56 height: 56 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x101318
                                                space_sea_2_cnt := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 13.0 line_spacing: 1.05 } } text: "" }
                                            }
                                            View { width: Fill height: Fit flow: Down spacing: 3
                                                space_sea_2_name := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 14.5 line_spacing: 1.15 } } text: "" }
                                                space_sea_2_desc := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                            }
                                        }
                                    }
                                }
                            }

                            space_safe_bottom := View { width: Fill height: 0 }
                        }
                    }

                    // ==================== SLICE 8: 稍后再看 (WATCH LATER) ====================
                    watchlater_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        watchlater_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            watchlater_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                wl_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 28.0 line_spacing: 1.05 } }
                                    text: "稍后再看"
                                }

                                wl_clear_btn := SolidView {
                                    width: Fit height: 32 padding: Inset { left: 10 right: 4 top: 0 bottom: 0 }
                                    align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000
                                    Label {
                                        width: Fit height: Fit
                                        padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                        draw_text +: { color: #xE53935 text_style: mod.themes.lan_font_regular { font_size: 12.5 line_spacing: 1.05 } }
                                        text: "清空"
                                    }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down
                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 18 right: 18 top: 14 bottom: 24 } spacing: 16

                                    wl_empty_label := Label {
                                        width: Fill height: Fit visible: false
                                        padding: Inset { left: 0 right: 0 top: 24 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.3 } }
                                        text: "稍后再看队列为空"
                                    }

                                    wl_row_0 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 96 height: 56 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                            wl_dur_0 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            wl_title_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                            wl_meta_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        wl_del_0 := SolidView { width: 32 height: 32 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000 mod.widgets.IconCloseX {} }
                                    }

                                    wl_row_1 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 96 height: 56 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                            wl_dur_1 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            wl_title_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                            wl_meta_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        wl_del_1 := SolidView { width: 32 height: 32 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000 mod.widgets.IconCloseX {} }
                                    }

                                    wl_row_2 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 96 height: 56 align: Align { x: 1.0 y: 1.0 } padding: Inset { right: 4 bottom: 4 left: 0 top: 0 } show_bg: true new_batch: true draw_bg.color: #x101318
                                            wl_dur_2 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 10.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            wl_title_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.25 } } text: "" }
                                            wl_meta_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "" }
                                        }
                                        wl_del_2 := SolidView { width: 32 height: 32 align: Align { x: 0.5 y: 0.5 } show_bg: true draw_bg.color: #x00000000 mod.widgets.IconCloseX {} }
                                    }
                                }
                            }

                            watchlater_safe_bottom := View { width: Fill height: 0 }
                        }
                    }

                    // ==================== SLICE 8: 关注与粉丝 (RELATIONS) ====================
                    relations_turnstile := mod.widgets.TurnstileView {
                        visible: false

                        relations_overlay := SolidView {
                            width: Fill height: Fill flow: Down
                            show_bg: true new_batch: true draw_bg.color: #x000000

                            relations_safe_top := View { width: Fill height: 0 }

                            View {
                                width: Fill height: 52 flow: Right align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 4 right: 16 top: 0 bottom: 0 } spacing: 4

                                rel_back_btn := SolidView {
                                    width: 44 height: 44 align: Align { x: 0.5 y: 0.5 }
                                    show_bg: true draw_bg.color: #x00000000
                                    mod.widgets.IconBack {}
                                }

                                Label {
                                    width: Fill height: Fit
                                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                                    draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_extralight { font_size: 28.0 line_spacing: 1.05 } }
                                    text: "关注与粉丝"
                                }
                            }

                            View {
                                width: Fill height: 36 flow: Right align: Align { x: 0.0 y: 1.0 } spacing: 24
                                padding: Inset { left: 18 right: 18 top: 0 bottom: 0 }

                                rel_tab_following := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                    rel_tab_following_on := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "关注" } }
                                    rel_tab_following_off := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "关注" } }
                                    View { width: 28 height: 2.5 rel_tab_following_bar := SolidView { width: 28 height: 2.5 show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                                rel_tab_followers := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                    rel_tab_followers_on := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "粉丝" } }
                                    rel_tab_followers_off := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "粉丝" } }
                                    View { width: 28 height: 2.5 rel_tab_followers_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                                rel_tab_blacks := SolidView {
                                    width: Fit height: 34 flow: Down align: Align { x: 0.5 y: 1.0 } spacing: 5 show_bg: true draw_bg.color: #x00000000
                                    rel_tab_blacks_on := View { width: Fit height: Fit visible: false Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_medium { font_size: 14.0 line_spacing: 1.05 } } text: "黑名单" } }
                                    rel_tab_blacks_off := View { width: Fit height: Fit Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x757B86 text_style: mod.themes.lan_font_regular { font_size: 14.0 line_spacing: 1.05 } } text: "黑名单" } }
                                    View { width: 28 height: 2.5 rel_tab_blacks_bar := SolidView { width: 28 height: 2.5 visible: false show_bg: true draw_bg.color: #x1BA1E2 } }
                                }
                            }

                            SolidView { width: Fill height: 1 show_bg: true draw_bg.color: #x1F232B }

                            ScrollYView {
                                width: Fill height: Fill flow: Down
                                View {
                                    width: Fill height: Fit flow: Down
                                    padding: Inset { left: 18 right: 18 top: 14 bottom: 24 } spacing: 16

                                    rel_empty_label := Label {
                                        width: Fill height: Fit visible: false
                                        padding: Inset { left: 0 right: 0 top: 24 bottom: 0 }
                                        draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.3 } }
                                        text: "暂无记录"
                                    }

                                    rel_row_0 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 42 height: 42 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13
                                            rel_init_0 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "U" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            rel_name_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 15.0 line_spacing: 1.1 } } text: "" }
                                            rel_sign_0 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                        Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "主页" }
                                    }

                                    rel_row_1 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 42 height: 42 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13
                                            rel_init_1 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "U" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            rel_name_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 15.0 line_spacing: 1.1 } } text: "" }
                                            rel_sign_1 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                        Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "主页" }
                                    }

                                    rel_row_2 := SolidView {
                                        width: Fill height: Fit flow: Right align: Align { x: 0.0 y: 0.5 } spacing: 12 show_bg: true draw_bg.color: #x00000000
                                        SolidView { width: 42 height: 42 align: Align { x: 0.5 y: 0.5 } show_bg: true new_batch: true draw_bg.color: #x0D0F13
                                            rel_init_2 := Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_medium { font_size: 16.0 line_spacing: 1.05 } } text: "U" }
                                        }
                                        View { width: Fill height: Fit flow: Down spacing: 3
                                            rel_name_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #xFFFFFF text_style: mod.themes.lan_font_regular { font_size: 15.0 line_spacing: 1.1 } } text: "" }
                                            rel_sign_2 := Label { width: Fill height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x7A808A text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.2 } } text: "" }
                                        }
                                        Label { width: Fit height: Fit padding: Inset { left: 0 right: 0 top: 0 bottom: 0 } draw_text +: { color: #x1BA1E2 text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.05 } } text: "主页" }
                                    }
                                }
                            }

                            relations_safe_bottom := View { width: Fill height: 0 }
                        }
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
    #[rust]
    pub audio_queue: bili_core::media::AudioQueueController,
    #[rust]
    pub plugin_manager: Option<lan_plugin_host::PluginManager>,
    #[rust]
    pub cold_launch_active: bool,
    #[rust]
    pub cold_launch_elapsed_s: f64,
    #[rust]
    pub cold_launch_last_time: Option<f64>,
    #[rust]
    pub mini_bar_clock: f32,
    #[rust]
    pub soft_suspend_last_tick: Option<std::time::Instant>,
    #[rust]
    pub player_fav_checks: [bool; 3],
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
        crate::mini_bar::script_mod(vm);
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
