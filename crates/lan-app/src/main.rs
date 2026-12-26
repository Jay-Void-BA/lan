// 「岚」（Lan）Makepad 2.0 mobile client entrypoint (Slice 1).
// No src/lib.rs: app_main! lives directly in src/main.rs for Android JNI_OnLoad and iOS UIApplicationMain.
// SPDX-License-Identifier: GPL-3.0-only

pub use makepad_widgets;
use makepad_widgets::*;

mod app;
mod bridge;
mod state;
mod theme;
mod turnstile;
mod widgets;

use crate::bridge::CoreBridge;
use crate::state::{AppPage, AppState};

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

                        // Layer 1: Primary 4-tab mobile shell.
                        root_shell := SolidView {
                            width: Fill
                            height: Fill
                            flow: Down
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x000000

                            safe_top_spacer := SolidView {
                                width: Fill
                                height: 0
                                show_bg: true
                                draw_bg.color: #x000000
                            }

                            // Active root page area.
                            content_stack := View {
                                width: Fill
                                height: Fill
                                flow: Overlay

                                // ---------------- DISCOVER ----------------
                                page_discover := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000

                                    // Single-row 48dp Metro Pivot top bar.
                                    pivot_bar := SolidView {
                                        width: Fill
                                        height: 48
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x000000

                                        pivot_clip := View {
                                            width: Fill
                                            height: Fill
                                            clip_x: true
                                            clip_y: true
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }

                                            pivot_scroll_row := View {
                                                width: Fit
                                                height: Fill
                                                flow: Right
                                                align: Align { x: 0.0 y: 0.5 }
                                                padding: Inset { left: 10 right: 0 top: 0 bottom: 0 }
                                                spacing: 6

                                                pivot_recommend := SolidView {
                                                    width: Fit
                                                    height: Fill
                                                    flow: Down
                                                    align: Align { x: 0.5 y: 0.5 }
                                                    padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    pivot_recommend_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xECEDF0
                                                            text_style +: { font_size: 18.0 }
                                                        }
                                                        text: "推荐"
                                                    }
                                                    pivot_recommend_bar := SolidView {
                                                        width: 24
                                                        height: 2.5
                                                        margin: Inset { left: 0 right: 0 top: 4 bottom: 0 }
                                                        show_bg: true
                                                        draw_bg.color: #x7CA3D1
                                                    }
                                                }

                                                pivot_popular := SolidView {
                                                    width: Fit
                                                    height: Fill
                                                    flow: Down
                                                    align: Align { x: 0.5 y: 0.5 }
                                                    padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    pivot_popular_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x9499A3
                                                            text_style +: { font_size: 15.0 }
                                                        }
                                                        text: "热门"
                                                    }
                                                    pivot_popular_bar := SolidView {
                                                        width: 24
                                                        height: 2.5
                                                        margin: Inset { left: 0 right: 0 top: 4 bottom: 0 }
                                                        show_bg: true
                                                        draw_bg.color: #x00000000
                                                    }
                                                }

                                                pivot_partition := SolidView {
                                                    width: Fit
                                                    height: Fill
                                                    flow: Down
                                                    align: Align { x: 0.5 y: 0.5 }
                                                    padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    pivot_partition_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x9499A3
                                                            text_style +: { font_size: 15.0 }
                                                        }
                                                        text: "分区"
                                                    }
                                                    pivot_partition_bar := SolidView {
                                                        width: 24
                                                        height: 2.5
                                                        margin: Inset { left: 0 right: 0 top: 4 bottom: 0 }
                                                        show_bg: true
                                                        draw_bg.color: #x00000000
                                                    }
                                                }

                                                pivot_live := SolidView {
                                                    width: Fit
                                                    height: Fill
                                                    flow: Down
                                                    align: Align { x: 0.5 y: 0.5 }
                                                    padding: Inset { left: 8 right: 8 top: 0 bottom: 0 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x00000000

                                                    pivot_live_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x9499A3
                                                            text_style +: { font_size: 15.0 }
                                                        }
                                                        text: "直播"
                                                    }
                                                    pivot_live_bar := SolidView {
                                                        width: 24
                                                        height: 2.5
                                                        margin: Inset { left: 0 right: 0 top: 4 bottom: 0 }
                                                        show_bg: true
                                                        draw_bg.color: #x00000000
                                                    }
                                                }

                                                // Subtle right-edge clipped peek hint (no ellipsis).
                                                pivot_peek := View {
                                                    width: Fit
                                                    height: Fill
                                                    flow: Down
                                                    align: Align { x: 0.0 y: 0.5 }
                                                    padding: Inset { left: 8 right: 12 top: 0 bottom: 0 }

                                                    pivot_peek_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x686D78
                                                            text_style +: { font_size: 15.0 }
                                                        }
                                                        text: "番剧"
                                                    }
                                                    View { width: 24 height: 2.5 margin: Inset { left: 0 right: 0 top: 4 bottom: 0 } }
                                                }
                                            }
                                        }

                                        // Fixed right "+1 竖屏" pill (>= 44x44dp hit zone).
                                        story_btn_wrap := SolidView {
                                            width: Fit
                                            height: Fill
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 6 right: 8 top: 0 bottom: 0 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x000000

                                            story_btn := RoundedView {
                                                width: Fit
                                                height: 30
                                                align: Align { x: 0.5 y: 0.5 }
                                                padding: Inset { left: 10 right: 10 top: 0 bottom: 0 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x141518
                                                draw_bg.border_color: #x262930
                                                draw_bg.border_size: 1.0
                                                draw_bg.border_radius: 15.0

                                                story_btn_label := Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #xECEDF0
                                                        text_style +: { font_size: 12.0 }
                                                    }
                                                    text: "+1 竖屏"
                                                }
                                            }
                                        }
                                    }

                                    // Feed + non-blocking Story / Toast overlay banners.
                                    discover_body := View {
                                        width: Fill
                                        height: Fill
                                        flow: Overlay

                                        feed_list := mod.widgets.FeedList {}

                                        story_banner := View {
                                            width: Fill
                                            height: Fill
                                            flow: Down
                                            align: Align { x: 0.0 y: 0.0 }
                                            padding: Inset { left: 12 right: 12 top: 8 bottom: 0 }
                                            visible: false

                                            story_banner_card := RoundedView {
                                                width: Fill
                                                height: Fit
                                                flow: Right
                                                align: Align { x: 0.0 y: 0.5 }
                                                padding: Inset { left: 14 right: 10 top: 12 bottom: 12 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x141518
                                                draw_bg.border_color: #x262930
                                                draw_bg.border_size: 1.0
                                                draw_bg.border_radius: 8.0

                                                View {
                                                    width: Fill
                                                    height: Fit
                                                    flow: Down
                                                    spacing: 3

                                                    story_banner_title := Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xECEDF0
                                                            text_style +: { font_size: 14.0 }
                                                        }
                                                        text: "竖屏 Story 模式预览"
                                                    }
                                                    story_banner_hint := Label {
                                                        width: Fill
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #x9499A3
                                                            text_style +: { font_size: 12.0 }
                                                        }
                                                        text: "沉浸式上下滑动竖屏流将在 Slice 5 接入"
                                                    }
                                                }

                                                story_close_btn := RoundedView {
                                                    width: Fit
                                                    height: Fit
                                                    margin: Inset { left: 10 right: 0 top: 0 bottom: 0 }
                                                    padding: Inset { left: 12 right: 12 top: 6 bottom: 6 }
                                                    show_bg: true
                                                    new_batch: true
                                                    draw_bg.color: #x1B1D22
                                                    draw_bg.border_color: #x262930
                                                    draw_bg.border_size: 1.0
                                                    draw_bg.border_radius: 6.0

                                                    story_close_label := Label {
                                                        width: Fit
                                                        height: Fit
                                                        draw_text +: {
                                                            color: #xECEDF0
                                                            text_style +: { font_size: 12.0 }
                                                        }
                                                        text: "关闭"
                                                    }
                                                }
                                            }
                                        }

                                        toast_banner := View {
                                            width: Fill
                                            height: Fill
                                            flow: Down
                                            align: Align { x: 0.5 y: 1.0 }
                                            padding: Inset { left: 20 right: 20 top: 0 bottom: 12 }
                                            visible: false

                                            toast_card := RoundedView {
                                                width: Fit
                                                height: Fit
                                                padding: Inset { left: 14 right: 14 top: 8 bottom: 8 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x141518
                                                draw_bg.border_color: #x262930
                                                draw_bg.border_size: 1.0
                                                draw_bg.border_radius: 8.0

                                                toast_label := Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #xECEDF0
                                                        text_style +: { font_size: 12.5 }
                                                    }
                                                    text: ""
                                                }
                                            }
                                        }
                                    }
                                }

                                // ---------------- DYNAMIC ----------------
                                page_dynamic := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000
                                    visible: false

                                    dynamic_top_bar := SolidView {
                                        width: Fill
                                        height: 48
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x000000

                                        dynamic_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 20.0 }
                                            }
                                            text: "动态"
                                        }
                                    }

                                    dynamic_divider := SolidView {
                                        width: Fill
                                        height: 1
                                        show_bg: true
                                        draw_bg.color: #x262930
                                    }

                                    View {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 20 bottom: 0 }

                                        dynamic_empty_card := RoundedView {
                                            width: Fill
                                            height: Fit
                                            flow: Down
                                            align: Align { x: 0.5 y: 0.0 }
                                            padding: Inset { left: 20 right: 20 top: 28 bottom: 28 }
                                            spacing: 10
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 8.0

                                            dynamic_empty_title := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #xECEDF0
                                                    text_style +: { font_size: 16.0 }
                                                }
                                                text: "登录后查看关注 UP 主动态"
                                            }

                                            dynamic_empty_hint := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9499A3
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "单列动态流与关注头像条将在 Slice 2 / 4 接入"
                                            }

                                            dynamic_back_discover_btn := RoundedView {
                                                width: Fit
                                                height: 40
                                                margin: Inset { left: 0 right: 0 top: 8 bottom: 0 }
                                                padding: Inset { left: 22 right: 22 top: 0 bottom: 0 }
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true
                                                new_batch: true
                                                draw_bg.color: #x7CA3D1
                                                draw_bg.border_radius: 8.0

                                                dynamic_back_discover_label := Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x000000
                                                        text_style +: { font_size: 13.5 }
                                                    }
                                                    text: "返回发现"
                                                }
                                            }
                                        }
                                    }
                                }

                                // ---------------- LIBRARY ----------------
                                page_library := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000
                                    visible: false

                                    library_top_bar := SolidView {
                                        width: Fill
                                        height: 48
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x000000

                                        library_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 20.0 }
                                            }
                                            text: "片库"
                                        }
                                    }

                                    library_divider := SolidView {
                                        width: Fill
                                        height: 1
                                        show_bg: true
                                        draw_bg.color: #x262930
                                    }

                                    // 4-segment pill bar: 历史 / 追番 / 收藏 / 离线.
                                    View {
                                        width: Fill
                                        height: 52
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 12 right: 12 top: 0 bottom: 0 }
                                        spacing: 8

                                        seg_history := RoundedView {
                                            width: Fill
                                            height: 34
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x22242A
                                            draw_bg.border_color: #x7CA3D1
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 17.0

                                            seg_history_label := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #xECEDF0
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "历史"
                                            }
                                        }

                                        seg_bangumi := RoundedView {
                                            width: Fill
                                            height: 34
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 17.0

                                            seg_bangumi_label := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9499A3
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "追番"
                                            }
                                        }

                                        seg_favorites := RoundedView {
                                            width: Fill
                                            height: 34
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 17.0

                                            seg_favorites_label := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9499A3
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "收藏"
                                            }
                                        }

                                        seg_offline := RoundedView {
                                            width: Fill
                                            height: 34
                                            align: Align { x: 0.5 y: 0.5 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 17.0

                                            seg_offline_label := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9499A3
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "离线"
                                            }
                                        }
                                    }

                                    View {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 12 bottom: 0 }

                                        library_empty_card := RoundedView {
                                            width: Fill
                                            height: Fit
                                            flow: Down
                                            align: Align { x: 0.5 y: 0.0 }
                                            padding: Inset { left: 20 right: 20 top: 32 bottom: 32 }
                                            spacing: 8
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 8.0

                                            library_empty_title := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #xECEDF0
                                                    text_style +: { font_size: 16.0 }
                                                }
                                                text: "暂无观看历史"
                                            }

                                            library_empty_hint := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x9499A3
                                                    text_style +: { font_size: 13.0 }
                                                }
                                                text: "浏览并播放视频后会在这里自动记录"
                                            }
                                        }
                                    }
                                }

                                // ---------------- PROFILE ----------------
                                page_profile := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000
                                    visible: false

                                    profile_top_bar := SolidView {
                                        width: Fill
                                        height: 48
                                        flow: Right
                                        align: Align { x: 0.0 y: 0.5 }
                                        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x000000

                                        profile_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 20.0 }
                                            }
                                            text: "我的"
                                        }
                                    }

                                    profile_divider := SolidView {
                                        width: Fill
                                        height: 1
                                        show_bg: true
                                        draw_bg.color: #x262930
                                    }

                                    View {
                                        width: Fill
                                        height: Fill
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 16 bottom: 0 }
                                        spacing: 12

                                        // Guest account card.
                                        profile_header_card := RoundedView {
                                            width: Fill
                                            height: Fit
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: 16
                                            spacing: 14
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 8.0

                                            profile_avatar := RoundedView {
                                                width: 48
                                                height: 48
                                                align: Align { x: 0.5 y: 0.5 }
                                                show_bg: true
                                                draw_bg.color: #x22242A
                                                draw_bg.border_color: #x262930
                                                draw_bg.border_size: 1.0
                                                draw_bg.border_radius: 24.0
                                            }

                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                spacing: 3

                                                profile_guest_name := Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #xECEDF0
                                                        text_style +: { font_size: 16.0 }
                                                    }
                                                    text: "未登录"
                                                }
                                                profile_guest_hint := Label {
                                                    width: Fill
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x9499A3
                                                        text_style +: { font_size: 12.5 }
                                                    }
                                                    text: "游客模式，登录后同步收藏与历史"
                                                }
                                            }
                                        }

                                        // Lightweight Settings row (Decision 2A).
                                        profile_settings_row := RoundedView {
                                            width: Fill
                                            height: Fit
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 14 right: 14 top: 12 bottom: 12 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 8.0

                                            View {
                                                width: Fill
                                                height: Fit
                                                flow: Down
                                                spacing: 2

                                                profile_settings_label := Label {
                                                    width: Fit
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #xECEDF0
                                                        text_style +: { font_size: 15.0 }
                                                    }
                                                    text: "设置"
                                                }
                                                profile_settings_hint := Label {
                                                    width: Fill
                                                    height: Fit
                                                    draw_text +: {
                                                        color: #x9499A3
                                                        text_style +: { font_size: 11.5 }
                                                    }
                                                    text: "主题、横屏顶栏、翻页动效与关于"
                                                }
                                            }

                                            profile_chev_dark := View {
                                                width: Fit height: Fit
                                                align: Align { x: 0.5 y: 0.5 }
                                                mod.widgets.IconChevronDark {}
                                            }
                                            profile_chev_light := View {
                                                width: Fit height: Fit
                                                align: Align { x: 0.5 y: 0.5 }
                                                visible: false
                                                mod.widgets.IconChevronLight {}
                                            }
                                        }

                                        // Zig Engine FFI active smoke status row.
                                        profile_zig_row := RoundedView {
                                            width: Fill
                                            height: Fit
                                            flow: Right
                                            align: Align { x: 0.0 y: 0.5 }
                                            padding: Inset { left: 14 right: 14 top: 12 bottom: 12 }
                                            show_bg: true
                                            new_batch: true
                                            draw_bg.color: #x141518
                                            draw_bg.border_color: #x262930
                                            draw_bg.border_size: 1.0
                                            draw_bg.border_radius: 8.0

                                            profile_zig_label := Label {
                                                width: Fill
                                                height: Fit
                                                draw_text +: {
                                                    color: #xECEDF0
                                                    text_style +: { font_size: 14.0 }
                                                }
                                                text: "Zig 底层引擎"
                                            }

                                            profile_zig_status := Label {
                                                width: Fit
                                                height: Fit
                                                draw_text +: {
                                                    color: #x7CA3D1
                                                    text_style +: { font_size: 12.5 }
                                                }
                                                text: "等待初始化"
                                            }
                                        }
                                    }
                                }
                            }

                            // Bottom 52dp inverted search bar (Discover tab ONLY, above Bottom Bar).
                            search_bar_container := SolidView {
                                width: Fill
                                height: 52
                                flow: Right
                                align: Align { x: 0.0 y: 0.5 }
                                padding: Inset { left: 10 right: 6 top: 0 bottom: 0 }
                                show_bg: true
                                new_batch: true
                                draw_bg.color: #x000000

                                search_input_pill := RoundedView {
                                    width: Fill
                                    height: 38
                                    flow: Right
                                    align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 14 right: 12 top: 0 bottom: 0 }
                                    spacing: 8
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x141518
                                    draw_bg.border_color: #x262930
                                    draw_bg.border_size: 1.0
                                    draw_bg.border_radius: 8.0

                                    search_icon_dark := View {
                                        width: Fit height: Fit
                                        mod.widgets.IconSearchDark {}
                                    }
                                    search_icon_light := View {
                                        width: Fit height: Fit
                                        visible: false
                                        mod.widgets.IconSearchLight {}
                                    }

                                    search_placeholder := Label {
                                        width: Fill
                                        height: Fit
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 13.5 }
                                        }
                                        text: "搜索视频、番剧或 UP 主"
                                    }
                                }

                                // Subtle weak-contrast Settings gear (visible when mini audio bar is inactive).
                                search_settings_btn := SolidView {
                                    width: 44
                                    height: 44
                                    align: Align { x: 0.5 y: 0.5 }
                                    margin: Inset { left: 2 right: 0 top: 0 bottom: 0 }
                                    show_bg: true
                                    draw_bg.color: #x00000000

                                    search_gear_dark := View {
                                        width: Fit height: Fit
                                        mod.widgets.IconSettingsDark {}
                                    }
                                    search_gear_light := View {
                                        width: Fit height: Fit
                                        visible: false
                                        mod.widgets.IconSettingsLight {}
                                    }
                                }
                            }

                            // 1px outline_variant divider above bottom navigation bar.
                            bottom_nav_divider := SolidView {
                                width: Fill
                                height: 1
                                show_bg: true
                                draw_bg.color: #x262930
                            }

                            // 4-tab 56dp bottom navigation bar (3A).
                            bottom_nav_bar := SolidView {
                                width: Fill
                                height: 56
                                flow: Right
                                show_bg: true
                                new_batch: true
                                draw_bg.color: #x000000

                                tab_discover := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.5 y: 0.5 }
                                    spacing: 2
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x00000000

                                    tab_discover_on_dark := View { width: Fit height: Fit mod.widgets.IconDiscoverActiveDark {} }
                                    tab_discover_off_dark := View { width: Fit height: Fit visible: false mod.widgets.IconDiscoverInactiveDark {} }
                                    tab_discover_on_light := View { width: Fit height: Fit visible: false mod.widgets.IconDiscoverActiveLight {} }
                                    tab_discover_off_light := View { width: Fit height: Fit visible: false mod.widgets.IconDiscoverInactiveLight {} }

                                    tab_discover_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #x7CA3D1
                                            text_style +: { font_size: 11.0 }
                                        }
                                        text: "发现"
                                    }
                                }

                                tab_dynamic := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.5 y: 0.5 }
                                    spacing: 2
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x00000000

                                    tab_dynamic_on_dark := View { width: Fit height: Fit visible: false mod.widgets.IconDynamicActiveDark {} }
                                    tab_dynamic_off_dark := View { width: Fit height: Fit mod.widgets.IconDynamicInactiveDark {} }
                                    tab_dynamic_on_light := View { width: Fit height: Fit visible: false mod.widgets.IconDynamicActiveLight {} }
                                    tab_dynamic_off_light := View { width: Fit height: Fit visible: false mod.widgets.IconDynamicInactiveLight {} }

                                    tab_dynamic_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 11.0 }
                                        }
                                        text: "动态"
                                    }
                                }

                                tab_library := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.5 y: 0.5 }
                                    spacing: 2
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x00000000

                                    tab_library_on_dark := View { width: Fit height: Fit visible: false mod.widgets.IconLibraryActiveDark {} }
                                    tab_library_off_dark := View { width: Fit height: Fit mod.widgets.IconLibraryInactiveDark {} }
                                    tab_library_on_light := View { width: Fit height: Fit visible: false mod.widgets.IconLibraryActiveLight {} }
                                    tab_library_off_light := View { width: Fit height: Fit visible: false mod.widgets.IconLibraryInactiveLight {} }

                                    tab_library_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 11.0 }
                                        }
                                        text: "片库"
                                    }
                                }

                                tab_profile := SolidView {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    align: Align { x: 0.5 y: 0.5 }
                                    spacing: 2
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x00000000

                                    tab_profile_on_dark := View { width: Fit height: Fit visible: false mod.widgets.IconProfileActiveDark {} }
                                    tab_profile_off_dark := View { width: Fit height: Fit mod.widgets.IconProfileInactiveDark {} }
                                    tab_profile_on_light := View { width: Fit height: Fit visible: false mod.widgets.IconProfileActiveLight {} }
                                    tab_profile_off_light := View { width: Fit height: Fit visible: false mod.widgets.IconProfileInactiveLight {} }

                                    tab_profile_label := Label {
                                        width: Fit
                                        height: Fit
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 11.0 }
                                        }
                                        text: "我的"
                                    }
                                }
                            }

                            safe_bottom_spacer := SolidView {
                                width: Fill
                                height: 0
                                show_bg: true
                                draw_bg.color: #x000000
                            }
                        }

                        // Layer 2: Settings sub-page wrapped in interruptible pseudo-3D TurnstileView.
                        settings_turnstile := mod.widgets.TurnstileView {
                            visible: false

                            settings_surface := SolidView {
                                width: Fill
                                height: Fill
                                flow: Down
                                show_bg: true
                                new_batch: true
                                draw_bg.color: #x000000

                                settings_safe_top := SolidView {
                                    width: Fill
                                    height: 0
                                    show_bg: true
                                    draw_bg.color: #x000000
                                }

                                settings_top_bar := SolidView {
                                    width: Fill
                                    height: 48
                                    flow: Right
                                    align: Align { x: 0.0 y: 0.5 }
                                    padding: Inset { left: 4 right: 16 top: 0 bottom: 0 }
                                    show_bg: true
                                    new_batch: true
                                    draw_bg.color: #x000000

                                    settings_back_btn := SolidView {
                                        width: 44
                                        height: 44
                                        align: Align { x: 0.5 y: 0.5 }
                                        show_bg: true
                                        draw_bg.color: #x00000000

                                        settings_back_dark := View {
                                            width: Fit height: Fit
                                            mod.widgets.IconBackDark {}
                                        }
                                        settings_back_light := View {
                                            width: Fit height: Fit
                                            visible: false
                                            mod.widgets.IconBackLight {}
                                        }
                                    }

                                    settings_title := Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { left: 4 right: 0 top: 0 bottom: 0 }
                                        draw_text +: {
                                            color: #xECEDF0
                                            text_style +: { font_size: 20.0 }
                                        }
                                        text: "设置"
                                    }
                                }

                                settings_divider := SolidView {
                                    width: Fill
                                    height: 1
                                    show_bg: true
                                    draw_bg.color: #x262930
                                }

                                View {
                                    width: Fill
                                    height: Fill
                                    flow: Down
                                    padding: Inset { left: 16 right: 16 top: 16 bottom: 0 }
                                    spacing: 10

                                    settings_group_display := Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { left: 2 right: 0 top: 0 bottom: 2 }
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 12.0 }
                                        }
                                        text: "外观与动效"
                                    }

                                    row_toggle_theme := RoundedView {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 13 bottom: 13 }
                                        spacing: 4
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x141518
                                        draw_bg.border_color: #x262930
                                        draw_bg.border_size: 1.0
                                        draw_bg.border_radius: 8.0

                                        theme_row_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 15.0 }
                                            }
                                            text: "外观主题"
                                        }
                                        theme_value_label := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #x7CA3D1
                                                text_style +: { font_size: 13.0 }
                                            }
                                            text: "OLED 纯黑深色"
                                        }
                                    }

                                    row_toggle_motion := RoundedView {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 13 bottom: 13 }
                                        spacing: 4
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x141518
                                        draw_bg.border_color: #x262930
                                        draw_bg.border_size: 1.0
                                        draw_bg.border_radius: 8.0

                                        motion_row_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 15.0 }
                                            }
                                            text: "页面转场动效"
                                        }
                                        motion_value_label := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #x7CA3D1
                                                text_style +: { font_size: 13.0 }
                                            }
                                            text: "Metro 3D 翻页（利落可打断）"
                                        }
                                    }

                                    settings_group_player := Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { left: 2 right: 0 top: 8 bottom: 2 }
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 12.0 }
                                        }
                                        text: "播放器"
                                    }

                                    row_toggle_landscape := RoundedView {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        padding: Inset { left: 16 right: 16 top: 13 bottom: 13 }
                                        spacing: 4
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x141518
                                        draw_bg.border_color: #x262930
                                        draw_bg.border_size: 1.0
                                        draw_bg.border_radius: 8.0

                                        landscape_row_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 15.0 }
                                            }
                                            text: "横屏播放器顶栏"
                                        }
                                        landscape_value_label := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #x7CA3D1
                                                text_style +: { font_size: 13.0 }
                                            }
                                            text: "外露赞/币/藏/享（对齐 BiliPai）"
                                        }
                                    }

                                    settings_group_about := Label {
                                        width: Fit
                                        height: Fit
                                        margin: Inset { left: 2 right: 0 top: 8 bottom: 2 }
                                        draw_text +: {
                                            color: #x9499A3
                                            text_style +: { font_size: 12.0 }
                                        }
                                        text: "关于"
                                    }

                                    settings_about_card := RoundedView {
                                        width: Fill
                                        height: Fit
                                        flow: Down
                                        padding: 16
                                        spacing: 8
                                        show_bg: true
                                        new_batch: true
                                        draw_bg.color: #x141518
                                        draw_bg.border_color: #x262930
                                        draw_bg.border_size: 1.0
                                        draw_bg.border_radius: 8.0

                                        about_card_title := Label {
                                            width: Fit
                                            height: Fit
                                            draw_text +: {
                                                color: #xECEDF0
                                                text_style +: { font_size: 15.0 }
                                            }
                                            text: "应用信息"
                                        }

                                        View {
                                            width: Fill height: Fit flow: Right
                                            about_name_key := Label {
                                                width: 72 height: Fit
                                                draw_text +: { color: #x9499A3 text_style +: { font_size: 12.5 } }
                                                text: "名称"
                                            }
                                            about_name_value := Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #xECEDF0 text_style +: { font_size: 12.5 } }
                                                text: "岚"
                                            }
                                        }

                                        View {
                                            width: Fill height: Fit flow: Right
                                            about_id_key := Label {
                                                width: 72 height: Fit
                                                draw_text +: { color: #x9499A3 text_style +: { font_size: 12.5 } }
                                                text: "包标识"
                                            }
                                            about_id_value := Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #xECEDF0 text_style +: { font_size: 12.5 } }
                                                text: "io.github.lan.mobile"
                                            }
                                        }

                                        View {
                                            width: Fill height: Fit flow: Right
                                            about_repo_key := Label {
                                                width: 72 height: Fit
                                                draw_text +: { color: #x9499A3 text_style +: { font_size: 12.5 } }
                                                text: "项目地址"
                                            }
                                            about_repo_value := Label {
                                                width: Fill height: Fit
                                                draw_text +: { color: #xECEDF0 text_style +: { font_size: 12.5 } }
                                                text: ""
                                            }
                                        }

                                        about_license_note := Label {
                                            width: Fill
                                            height: Fit
                                            margin: Inset { left: 0 right: 0 top: 4 bottom: 0 }
                                            draw_text +: {
                                                color: #x9499A3
                                                text_style +: { font_size: 11.5 }
                                            }
                                            text: "GNU GPL v3.0 协议开源，协议参考 jay3-yy/BiliPai"
                                        }
                                    }
                                }

                                settings_safe_bottom := SolidView {
                                    width: Fill
                                    height: 0
                                    show_bg: true
                                    draw_bg.color: #x000000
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
    pub bounce_next_frame: NextFrame,
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.startup(cx);
    }

    fn handle_signal(&mut self, cx: &mut Cx) {
        self.handle_signals(cx);
    }

    fn handle_back_pressed(&mut self, cx: &mut Cx) -> bool {
        if self.state.active_page == AppPage::Settings {
            self.close_settings(cx);
            return true;
        }
        false
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        crate::theme::script_mod(vm);
        crate::turnstile::script_mod(vm);
        crate::widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if let Event::WindowGeomChange(ev) = event {
            self.handle_geom_change(cx, ev);
        }
        self.match_event(cx, event);
        self.handle_pivot_bounce_frame(cx, event);
        self.handle_ui_hits(cx, event);
        self.ui
            .handle_event(cx, event, &mut Scope::with_data(&mut self.state));
        self.drain_intents(cx);
    }
}
