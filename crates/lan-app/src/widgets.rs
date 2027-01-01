// Metro UI v3 reusable widgets, crisp 1.5px SVG Vector icons, borderless GPU shaders,
// WP Razor Toggle, frameless dual-column FeedList, SearchResultList, and CommentList.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

use bili_core::api::discover::{format_count_cn, format_duration, FeedCard};
use bili_core::api::player::CommentItem;
use makepad_widgets::image_cache::ImageCacheImpl;
use makepad_widgets::makepad_platform::event::TouchState;
use makepad_widgets::*;

use crate::state::{
    strip_middle_dots, truncate_display_width, wrap_two_lines_cjk, AppState, OverlayPage, UiIntent,
};

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // ---------------- Crisp 1.5px SVG Vector Icons (OLED Pure Black v3) ----------------
    mod.widgets.IconSearch = Vector {
        width: 17 height: 17 viewbox: vec4(0 0 24 24)
        Path { d: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z" fill: false stroke: #x7A808A stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M21 21l-4.35-4.35" fill: false stroke: #x7A808A stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconSearchCyan = Vector {
        width: 17 height: 17 viewbox: vec4(0 0 24 24)
        Path { d: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z" fill: false stroke: #x1BA1E2 stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M21 21l-4.35-4.35" fill: false stroke: #x1BA1E2 stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconSettings = Vector {
        width: 19 height: 19 viewbox: vec4(0 0 24 24)
        Path { d: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z" fill: false stroke: #x757B86 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M12 3v2M12 19v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M3 12h2M19 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" fill: false stroke: #x757B86 stroke_width: 1.5 stroke_linecap: "round" }
    }
    mod.widgets.IconBack = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M15 18l-6-6 6-6" fill: false stroke: #xFFFFFF stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconCloseDown = Vector {
        width: 20 height: 20 viewbox: vec4(0 0 24 24)
        Path { d: "M6 9l6 6 6-6" fill: false stroke: #xB8BEC8 stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconCloseX = Vector {
        width: 16 height: 16 viewbox: vec4(0 0 24 24)
        Path { d: "M6 6l12 12M18 6L6 18" fill: false stroke: #xB8BEC8 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconPlayMini = Vector {
        width: 10 height: 10 viewbox: vec4(0 0 24 24)
        Path { d: "M6 4l14 8-14 8z" fill: false stroke: #xFFFFFF stroke_width: 2.0 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconPauseMini = Vector {
        width: 10 height: 10 viewbox: vec4(0 0 24 24)
        Path { d: "M8 5v14M16 5v14" fill: false stroke: #xFFFFFF stroke_width: 2.6 stroke_linecap: "round" }
    }
    mod.widgets.IconPlayStage = Vector {
        width: 18 height: 18 viewbox: vec4(0 0 24 24)
        Path { d: "M7 5l12 7-12 7z" fill: false stroke: #xFFFFFF stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconPauseStage = Vector {
        width: 18 height: 18 viewbox: vec4(0 0 24 24)
        Path { d: "M8 5v14M16 5v14" fill: false stroke: #xFFFFFF stroke_width: 2.0 stroke_linecap: "round" }
    }
    mod.widgets.IconFullscreen = Vector {
        width: 17 height: 17 viewbox: vec4(0 0 24 24)
        Path { d: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" fill: false stroke: #xFFFFFF stroke_width: 1.6 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconMore = Vector {
        width: 18 height: 18 viewbox: vec4(0 0 24 24)
        Path { d: "M12 5v1M12 11.5v1M12 18v1" fill: false stroke: #xFFFFFF stroke_width: 2.4 stroke_linecap: "round" }
    }
    mod.widgets.IconHeart = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 20s-7-4.5-8.6-8.4C2 8.2 4.3 5 7.5 5c1.9 0 3.4 1 4.5 2.5C13.1 6 14.6 5 16.5 5 19.7 5 22 8.2 20.6 11.6 19 15.5 12 20 12 20z" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconHeartActive = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 20s-7-4.5-8.6-8.4C2 8.2 4.3 5 7.5 5c1.9 0 3.4 1 4.5 2.5C13.1 6 14.6 5 16.5 5 19.7 5 22 8.2 20.6 11.6 19 15.5 12 20 12 20z" fill: false stroke: #x38BDF8 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconCoin = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" }
        Path { d: "M9 9h6M12 9v7" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" }
    }
    mod.widgets.IconCoinActive = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #x38BDF8 stroke_width: 1.8 stroke_linecap: "round" }
        Path { d: "M9 9h6M12 9v7" fill: false stroke: #x38BDF8 stroke_width: 1.8 stroke_linecap: "round" }
    }
    mod.widgets.IconStar = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 17l-5.2 2.7 1-5.9-4.3-4.1 5.9-.8z" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconStarActive = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 17l-5.2 2.7 1-5.9-4.3-4.1 5.9-.8z" fill: false stroke: #x38BDF8 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconComment = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M4 5h16v11H8l-4 4z" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconShare = Vector {
        width: 21 height: 21 viewbox: vec4(0 0 24 24)
        Path { d: "M14 5l6 6-6 6" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M20 11H9a5 5 0 0 0-5 5v3" fill: false stroke: #xE6EBF2 stroke_width: 1.5 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconGuestGlyph = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z" fill: false stroke: #x8A909B stroke_width: 1.5 stroke_linecap: "round" }
        Path { d: "M5 20a7 7 0 0 1 14 0" fill: false stroke: #x8A909B stroke_width: 1.5 stroke_linecap: "round" }
    }

    // ---------------- GPU Mask & Borderless Scrim Shaders ----------------
    mod.widgets.CornerMask = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            color: #x000000
            radius: uniform(4.0)
            pixel: fn() {
                let p = self.pos * self.rect_size
                let half = self.rect_size * 0.5
                let r = vec2(self.radius self.radius)
                let q = abs(p - half) - (half - r)
                let dist = length(max(q vec2(0.0 0.0))) + min(max(q.x q.y) 0.0) - self.radius
                let alpha = clamp(dist + 0.5 0.0 1.0)
                return vec4(self.color.x * alpha self.color.y * alpha self.color.z * alpha alpha)
            }
        }
    }

    // Smooth borderless bottom scrim shader for video cover text (zero black pill capsules).
    mod.widgets.CoverScrim = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            pixel: fn() {
                let t = clamp(self.pos.y 0.0 1.0)
                let a = clamp(t * (0.24 + 0.72 * t) 0.0 0.90)
                return vec4(0.0 0.0 0.0 a)
            }
        }
    }

    // Deeper smooth scrim for Story / Player bottom overlays.
    mod.widgets.DeepBottomScrim = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            pixel: fn() {
                let t = clamp(self.pos.y 0.0 1.0)
                let a = t * (0.28 + 0.64 * t)
                return vec4(0.0 0.0 0.0 clamp(a 0.0 0.92))
            }
        }
    }

    // Smooth top scrim for Story / Player top controls.
    mod.widgets.TopScrim = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            pixel: fn() {
                let t = clamp(1.0 - self.pos.y 0.0 1.0)
                let a = t * (0.18 + 0.68 * t)
                return vec4(0.0 0.0 0.0 clamp(a 0.0 0.86))
            }
        }
    }

    // Pure OLED #x000000 fade strip backing bottom borderless search dock.
    mod.widgets.SearchDockScrim = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            pixel: fn() {
                let t = clamp(self.pos.y / 0.34 0.0 1.0)
                let a = t * (2.0 - t)
                return vec4(0.0 0.0 0.0 a)
            }
        }
    }

    // Subtle vertical #x1BA1E2 edge cue indicating right-swipe opens Negative-1 Story.
    mod.widgets.StoryEdgeCue = View {
        width: 2.5
        height: 44
        show_bg: true
        draw_bg +: {
            pixel: fn() {
                let d = abs(self.pos.y - 0.5) * 2.0
                let a = max(1.0 - d * d 0.0) * 0.72
                return vec4(0.106 * a 0.631 * a 0.886 * a a)
            }
        }
    }

    // Authentic Windows Phone razor rectangular toggle switch (44x20dp, 1.5dp micro-chamfer).
    mod.widgets.WpToggle = View {
        width: 44
        height: 20
        show_bg: true
        new_batch: true
        draw_bg +: {
            is_on: uniform(1.0)
            pixel: fn() {
                let p = self.pos * self.rect_size
                let half = self.rect_size * 0.5
                let r = vec2(1.5 1.5)
                let q = abs(p - half) - (half - r)
                let d_out = length(max(q vec2(0.0 0.0))) + min(max(q.x q.y) 0.0) - 1.5
                let a_out = clamp(0.5 - d_out 0.0 1.0)
                let a_hole = clamp(-d_out - 1.0 0.0 1.0)
                let border_mask = clamp(a_out - a_hole 0.0 1.0)

                let on = clamp(self.is_on 0.0 1.0)
                let br = 0.722 + (0.106 - 0.722) * on
                let bg = 0.745 + (0.631 - 0.745) * on
                let bb = 0.784 + (0.886 - 0.784) * on

                // Sharp 0px inner cyan fill inset 3.0dp when ON.
                let ix1 = self.rect_size.x - 3.0
                let iy1 = self.rect_size.y - 3.0
                let dx_in = min(p.x - 3.0 ix1 - p.x)
                let dy_in = min(p.y - 3.0 iy1 - p.y)
                let fx = clamp(dx_in + 0.5 0.0 1.0)
                let fy = clamp(dy_in + 0.5 0.0 1.0)
                let fill_mask = fx * fy * on

                // Crisp 10x20 pure #xFFFFFF rectangular thumb flush left (OFF) or right (ON).
                let tx0 = (self.rect_size.x - 10.0) * on
                let tx1 = tx0 + 10.0
                let dx_t = min(p.x - tx0 tx1 - p.x)
                let dy_t = min(p.y self.rect_size.y - p.y)
                let thumb_mask = clamp(dx_t + 0.5 0.0 1.0) * clamp(dy_t + 0.5 0.0 1.0)

                let r1 = 0.106 * fill_mask
                let g1 = 0.631 * fill_mask
                let b1 = 0.886 * fill_mask
                let a1 = fill_mask

                let ib = 1.0 - border_mask
                let r2 = br * border_mask + r1 * ib
                let g2 = bg * border_mask + g1 * ib
                let b2 = bb * border_mask + b1 * ib
                let a2 = border_mask + a1 * ib

                let it = 1.0 - thumb_mask
                let r3 = thumb_mask + r2 * it
                let g3 = thumb_mask + g2 * it
                let b3 = thumb_mask + b2 * it
                let a3 = thumb_mask + a2 * it
                return vec4(r3 g3 b3 a3)
            }
        }
    }

    // ---------------- Frameless Metro Video Card (16:10 + Bottom Scrim) ----------------
    mod.widgets.VideoCard = View {
        width: Fill
        height: Fit
        flow: Down
        spacing: 0

        card_content := View {
            width: Fill
            height: Fit
            flow: Down

            cover_box := View {
                width: Fill
                height: 112
                flow: Overlay
                clip_x: true
                clip_y: true

                cover_placeholder := SolidView {
                    width: Fill
                    height: Fill
                    show_bg: true
                    draw_bg.color: #x0A0B0D
                }

                cover_blur_bg := Image {
                    width: Fill
                    height: Fill
                    fit: ImageFit.Stretch
                    visible: false
                }

                portrait_scrim := SolidView {
                    width: Fill
                    height: Fill
                    show_bg: true
                    draw_bg.color: #x00000070
                    visible: false
                }

                cover_main := Image {
                    width: Fill
                    height: Fill
                    fit: ImageFit.Biggest
                    visible: false
                }

                cover_portrait := Image {
                    width: Fill
                    height: Fill
                    fit: ImageFit.Smallest
                    visible: false
                }

                // Borderless bottom gradient scrim (height 54dp for crisp legibility over bright covers).
                scrim_align := View {
                    width: Fill
                    height: Fill
                    flow: Down
                    align: Align { x: 0.0 y: 1.0 }

                    cover_scrim := mod.widgets.CoverScrim {
                        width: Fill
                        height: 54
                    }
                }

                corner_mask := mod.widgets.CornerMask {
                    draw_bg +: {
                        color: #x000000
                        radius: 4.0
                    }
                }

                // Borderless crisp white metadata directly over gradient scrim.
                badge_layer := View {
                    width: Fill
                    height: Fill
                    flow: Down
                    align: Align { x: 0.0 y: 1.0 }
                    padding: Inset { left: 6 right: 6 top: 0 bottom: 5 }

                    badge_row := View {
                        width: Fill
                        height: Fit
                        flow: Right
                        align: Align { x: 0.0 y: 0.5 }
                        spacing: 3

                        play_icon := View {
                            width: Fit
                            height: Fit
                            align: Align { x: 0.5 y: 0.5 }
                            mod.widgets.IconPlayMini {}
                        }

                        live_dot := SolidView {
                            width: 4
                            height: 4
                            show_bg: true
                            draw_bg.color: #xE53935
                            visible: false
                        }

                        live_word := Label {
                            width: Fit
                            height: Fit
                            visible: false
                            draw_text +: {
                                color: #xFFFFFF
                                text_style: mod.themes.lan_font_bold { font_size: 9.5 }
                            }
                            text: "LIVE"
                        }

                        play_label := Label {
                            width: Fit
                            height: Fit
                            draw_text +: {
                                color: #xFFFFFF
                                text_style: mod.themes.lan_font_medium { font_size: 11.0 }
                            }
                            text: ""
                        }

                        View { width: Fill height: 1 }

                        dur_label := Label {
                            width: Fit
                            height: Fit
                            draw_text +: {
                                color: #xFFFFFF
                                text_style: mod.themes.lan_font_medium { font_size: 11.0 }
                            }
                            text: ""
                        }
                    }
                }
            }

            title_wrap := View {
                width: Fill
                height: Fit
                flow: Down
                margin: Inset { top: 6 left: 0 right: 0 bottom: 0 }

                title_line_1 := Label {
                    width: Fill
                    height: 22
                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                    draw_text +: {
                        color: #xF3F5F8
                        text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.1 }
                    }
                    text: ""
                }

                title_line_2 := Label {
                    width: Fill
                    height: 22
                    padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                    margin: Inset { top: 0 left: 0 right: 0 bottom: 0 }
                    draw_text +: {
                        color: #xF3F5F8
                        text_style: mod.themes.lan_font_regular { font_size: 13.0 line_spacing: 1.1 }
                    }
                    text: ""
                }
            }

            up_label := Label {
                width: Fill
                height: Fit
                padding: Inset { left: 0 right: 0 top: 0 bottom: 0 }
                margin: Inset { top: 4 left: 0 right: 0 bottom: 0 }
                draw_text +: {
                    color: #x7A808A
                    text_style: mod.themes.lan_font_regular { font_size: 11.5 line_spacing: 1.18 }
                }
                text: ""
            }
        }
    }

    mod.widgets.VideoSkeletonCard = View {
        width: Fill
        height: Fit
        flow: Down

        sk_cover := RoundedView {
            width: Fill
            height: 112
            show_bg: true
            draw_bg.color: #x0A0B0D
            draw_bg.border_radius: 4.0
        }
        sk_line1 := SolidView {
            width: Fill
            height: 12
            margin: Inset { top: 9 right: 10 left: 0 bottom: 0 }
            show_bg: true
            draw_bg.color: #x0D0F13
        }
        sk_line2 := SolidView {
            width: 96
            height: 10
            margin: Inset { top: 7 left: 0 right: 0 bottom: 0 }
            show_bg: true
            draw_bg.color: #x0A0B0D
        }
    }

    mod.widgets.DualCardRow = View {
        width: Fill
        height: Fit
        flow: Right
        padding: Inset { left: 12 right: 12 top: 0 bottom: 16 }
        spacing: 8

        left_card := mod.widgets.VideoCard {}
        right_card := mod.widgets.VideoCard {}
    }

    mod.widgets.DualSkeletonRow = View {
        width: Fill
        height: Fit
        flow: Right
        padding: Inset { left: 12 right: 12 top: 0 bottom: 16 }
        spacing: 8

        sk_left := mod.widgets.VideoSkeletonCard {}
        sk_right := mod.widgets.VideoSkeletonCard {}
    }

    mod.widgets.TopSpacer = View {
        width: Fill
        height: 10
    }

    mod.widgets.FooterSpacer = View {
        width: Fill
        height: 112
    }

    // Frameless error strip (no gray rounded card box).
    mod.widgets.ErrorBar = View {
        width: Fill
        height: Fit
        flow: Down
        padding: Inset { left: 12 right: 12 top: 4 bottom: 14 }

        SolidView {
            width: Fill
            height: 1
            show_bg: true
            draw_bg.color: #x1BA1E2
        }

        error_row := View {
            width: Fill
            height: Fit
            flow: Right
            align: Align { x: 0.0 y: 0.5 }
            padding: Inset { left: 0 right: 0 top: 10 bottom: 6 }

            error_label := Label {
                width: Fill
                height: Fit
                draw_text +: {
                    color: #xE57373
                    text_style: mod.themes.lan_font_regular { font_size: 12.5 }
                }
                text: "加载失败，请检查网络后重试"
            }

            retry_btn := SolidView {
                width: Fit
                height: Fit
                padding: Inset { left: 12 right: 2 top: 4 bottom: 4 }
                show_bg: true
                new_batch: true
                draw_bg.color: #x00000000

                retry_label := Label {
                    width: Fit
                    height: Fit
                    draw_text +: {
                        color: #x1BA1E2
                        text_style: mod.themes.lan_font_medium { font_size: 12.5 }
                    }
                    text: "重试"
                }
            }
        }
    }

    mod.widgets.FeedListBase = #(FeedList::register_widget(vm))
    mod.widgets.FeedList = set_type_default() do mod.widgets.FeedListBase {
        width: Fill
        height: Fill
        flow: Overlay

        portal_list := PortalList {
            width: Fill
            height: Fill
            flow: Down

            TopSpacer := mod.widgets.TopSpacer {}
            ErrorBar := mod.widgets.ErrorBar {}
            DualCardRow := mod.widgets.DualCardRow {}
            DualSkeletonRow := mod.widgets.DualSkeletonRow {}
            FooterSpacer := mod.widgets.FooterSpacer {}
        }
    }

    // ---------------- Horizontal Video Row (Search Results & Related Videos) ----------------
    mod.widgets.CompactVideoRow = View {
        width: Fill
        height: Fit
        flow: Down
        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }

        row_inner := View {
            width: Fill
            height: Fit
            flow: Right
            padding: Inset { left: 0 right: 0 top: 10 bottom: 12 }
            spacing: 12

            row_cover_box := View {
                width: 128
                height: 80
                flow: Overlay
                clip_x: true
                clip_y: true

                row_placeholder := SolidView {
                    width: Fill
                    height: Fill
                    show_bg: true
                    draw_bg.color: #x0A0B0D
                }

                row_cover_img := Image {
                    width: Fill
                    height: Fill
                    fit: ImageFit.Biggest
                    visible: false
                }

                row_scrim_align := View {
                    width: Fill
                    height: Fill
                    flow: Down
                    align: Align { x: 0.0 y: 1.0 }
                    mod.widgets.CoverScrim { width: Fill height: 40 }
                }

                mod.widgets.CornerMask {
                    draw_bg +: {
                        color: #x000000
                        radius: 4.0
                    }
                }

                row_badge_align := View {
                    width: Fill
                    height: Fill
                    flow: Down
                    align: Align { x: 1.0 y: 1.0 }
                    padding: Inset { left: 5 right: 5 top: 0 bottom: 4 }

                    row_dur_label := Label {
                        width: Fit
                        height: Fit
                        draw_text +: {
                            color: #xFFFFFF
                            text_style: mod.themes.lan_font_medium { font_size: 10.5 }
                        }
                        text: ""
                    }
                }
            }

            row_text_col := View {
                width: Fill
                height: Fit
                flow: Down
                spacing: 5

                row_title := Label {
                    width: Fill
                    height: Fit
                    draw_text +: {
                        color: #xF3F5F8
                        text_style: mod.themes.lan_font_regular { font_size: 13.5 line_spacing: 1.32 }
                    }
                    text: ""
                }

                row_up := Label {
                    width: Fill
                    height: Fit
                    draw_text +: {
                        color: #x7A808A
                        text_style: mod.themes.lan_font_regular { font_size: 11.5 }
                    }
                    text: ""
                }

                row_views := Label {
                    width: Fill
                    height: Fit
                    draw_text +: {
                        color: #x575C66
                        text_style: mod.themes.lan_font_regular { font_size: 11.0 }
                    }
                    text: ""
                }
            }
        }

        SolidView {
            width: Fill
            height: 1
            show_bg: true
            draw_bg.color: #x1F232B
        }
    }

    mod.widgets.SearchResultListBase = #(SearchResultList::register_widget(vm))
    mod.widgets.SearchResultList = set_type_default() do mod.widgets.SearchResultListBase {
        width: Fill
        height: Fill
        flow: Overlay

        portal_list := PortalList {
            width: Fill
            height: Fill
            flow: Down

            CompactVideoRow := mod.widgets.CompactVideoRow {}
            FooterSpacer := View { width: Fill height: 36 }
        }
    }

    // ---------------- Frameless Comment Row ----------------
    mod.widgets.CommentRow = View {
        width: Fill
        height: Fit
        flow: Down
        padding: Inset { left: 16 right: 16 top: 0 bottom: 0 }

        c_inner := View {
            width: Fill
            height: Fit
            flow: Right
            padding: Inset { left: 0 right: 0 top: 12 bottom: 12 }
            spacing: 10

            c_avatar := RoundedView {
                width: 30
                height: 30
                align: Align { x: 0.5 y: 0.5 }
                show_bg: true
                new_batch: true
                draw_bg.color: #x0D0F13
                draw_bg.border_radius: 4.0

                c_initial := Label {
                    width: Fit
                    height: Fit
                    draw_text +: {
                        color: #x9EA4AE
                        text_style: mod.themes.lan_font_medium { font_size: 12.0 }
                    }
                    text: ""
                }
            }

            c_main := View {
                width: Fill
                height: Fit
                flow: Down
                spacing: 5

                c_head := View {
                    width: Fill
                    height: Fit
                    flow: Right
                    align: Align { x: 0.0 y: 0.5 }

                    c_author := Label {
                        width: Fill
                        height: Fit
                        draw_text +: {
                            color: #x9EA4AE
                            text_style: mod.themes.lan_font_medium { font_size: 12.5 }
                        }
                        text: ""
                    }

                    c_like_btn := SolidView {
                        width: Fit
                        height: Fit
                        padding: Inset { left: 8 right: 0 top: 2 bottom: 2 }
                        show_bg: true
                        new_batch: true
                        draw_bg.color: #x00000000

                        c_like_label := Label {
                            width: Fit
                            height: Fit
                            draw_text +: {
                                color: #x575C66
                                text_style: mod.themes.lan_font_regular { font_size: 11.0 }
                            }
                            text: ""
                        }
                    }
                }

                c_body := Label {
                    width: Fill
                    height: Fit
                    draw_text +: {
                        color: #xF3F5F8
                        text_style: mod.themes.lan_font_light { font_size: 13.5 line_spacing: 1.48 }
                    }
                    text: ""
                }

                c_reply_wrap := View {
                    width: Fit
                    height: Fit
                    visible: false
                    padding: Inset { left: 0 right: 0 top: 2 bottom: 0 }

                    c_reply_btn := SolidView {
                        width: Fit
                        height: Fit
                        padding: Inset { left: 0 right: 8 top: 2 bottom: 2 }
                        show_bg: true
                        new_batch: true
                        draw_bg.color: #x00000000

                        c_reply_label := Label {
                            width: Fit
                            height: Fit
                            draw_text +: {
                                color: #x1BA1E2
                                text_style: mod.themes.lan_font_regular { font_size: 12.0 }
                            }
                            text: ""
                        }
                    }
                }
            }
        }

        SolidView {
            width: Fill
            height: 1
            show_bg: true
            draw_bg.color: #x1F232B
        }
    }

    mod.widgets.CommentListBase = #(CommentList::register_widget(vm))
    mod.widgets.CommentList = set_type_default() do mod.widgets.CommentListBase {
        width: Fill
        height: Fill
        flow: Overlay

        portal_list := PortalList {
            width: Fill
            height: Fill
            flow: Down

            CommentRow := mod.widgets.CommentRow {}
            FooterSpacer := View { width: Fill height: 40 }
        }
    }

    mod.widgets.NestedReplyListBase = #(NestedReplyList::register_widget(vm))
    mod.widgets.NestedReplyList = set_type_default() do mod.widgets.NestedReplyListBase {
        width: Fill
        height: Fill
        flow: Overlay

        portal_list := PortalList {
            width: Fill
            height: Fill
            flow: Down

            CommentRow := mod.widgets.CommentRow {}
            FooterSpacer := View { width: Fill height: 40 }
        }
    }
}

pub fn set_wp_toggle_visual(cx: &mut Cx, toggle: ViewRef, is_on: bool) {
    let v = if is_on { 1.0f32 } else { 0.0f32 };
    if let Some(mut inner) = toggle.borrow_mut() {
        inner
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(is_on), &[v]);
        inner.redraw(cx);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DragAxis {
    #[default]
    None,
    Horizontal,
    Vertical,
}

#[derive(Script, ScriptHook, Widget)]
pub struct FeedList {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    last_cover_h: f64,
    #[rust]
    sized_rows: HashMap<usize, bool>,
    #[rust]
    error_retry_area: Area,
    #[rust]
    card_hit_areas: Vec<(Area, FeedCard)>,
    #[rust]
    drag_start: Option<Vec2d>,
    #[rust]
    last_drag_y: Option<f64>,
    #[rust]
    drag_axis: DragAxis,
}

impl FeedList {
    fn populate_card(
        &mut self,
        cx: &mut Cx,
        card_widget: &WidgetRef,
        card: &FeedCard,
        state: &mut AppState,
        cover_h: f64,
        height_changed: bool,
    ) {
        let content = card_widget.view(cx, ids!(card_content));
        content.set_visible(cx, true);

        if height_changed {
            let mut cover_box = content.view(cx, ids!(cover_box));
            script_apply_eval!(cx, cover_box, { height: #(cover_h) });
        }

        let units_per_line = if state.viewport_width <= 370.0 {
            16
        } else {
            18
        };
        let clean_title = strip_middle_dots(&card.title);
        let display_title = wrap_two_lines_cjk(&clean_title, units_per_line);
        let mut lines = display_title.split('\n');
        let line1 = lines.next().unwrap_or("");
        let line2 = lines.next().unwrap_or("");
        content
            .label(cx, ids!(title_line_1))
            .set_text(cx, line1);
        content
            .label(cx, ids!(title_line_2))
            .set_text(cx, line2);

        let clean_up = strip_middle_dots(&card.up_name);
        let up_max_units = if state.viewport_width <= 370.0 {
            16
        } else {
            18
        };
        let up_text = truncate_display_width(&clean_up, up_max_units);
        content.label(cx, ids!(up_label)).set_text(cx, &up_text);

        let metric_value = if card.is_live {
            card.online_count
        } else {
            card.view_count
        };
        let metric_text = format_count_cn(metric_value);
        content
            .label(cx, ids!(play_label))
            .set_text(cx, &metric_text);

        content
            .view(cx, ids!(play_icon))
            .set_visible(cx, !card.is_live);
        content
            .view(cx, ids!(live_dot))
            .set_visible(cx, card.is_live);
        content
            .view(cx, ids!(live_word))
            .set_visible(cx, card.is_live);

        let right_text = if card.is_live {
            if card.badge.is_empty() {
                "直播".to_string()
            } else {
                truncate_display_width(&strip_middle_dots(&card.badge), 10)
            }
        } else {
            format_duration(card.duration_secs)
        };
        content.label(cx, ids!(dur_label)).set_text(cx, &right_text);

        // Cover textures (with 1/8 downsampled pre-blurred backdrop for portrait covers).
        let placeholder = content.view(cx, ids!(cover_placeholder));
        let blur_img_ref = content.image(cx, ids!(cover_blur_bg));
        let scrim = content.view(cx, ids!(portrait_scrim));
        let main_img_ref = content.image(cx, ids!(cover_main));
        let portrait_img_ref = content.image(cx, ids!(cover_portrait));

        if let Some(tex) = state.covers.get(&card.cover_url).cloned() {
            placeholder.set_visible(cx, false);
            if tex.is_portrait {
                main_img_ref.set_visible(cx, false);
                portrait_img_ref.set_visible(cx, true);
                if let Some(mut img) = portrait_img_ref.borrow_mut() {
                    img.set_texture(Some(tex.main.clone()), 0);
                }
                if let Some(blur_tex) = tex.blur {
                    blur_img_ref.set_visible(cx, true);
                    scrim.set_visible(cx, true);
                    if let Some(mut img) = blur_img_ref.borrow_mut() {
                        img.set_texture(Some(blur_tex), 0);
                    }
                } else {
                    blur_img_ref.set_visible(cx, false);
                    scrim.set_visible(cx, false);
                }
            } else {
                blur_img_ref.set_visible(cx, false);
                scrim.set_visible(cx, false);
                portrait_img_ref.set_visible(cx, false);
                main_img_ref.set_visible(cx, true);
                if let Some(mut img) = main_img_ref.borrow_mut() {
                    img.set_texture(Some(tex.main), 0);
                }
            }
        } else {
            placeholder.set_visible(cx, true);
            blur_img_ref.set_visible(cx, false);
            scrim.set_visible(cx, false);
            main_img_ref.set_visible(cx, false);
            portrait_img_ref.set_visible(cx, false);

            if !card.cover_url.is_empty()
                && !state.in_flight_covers.contains(&card.cover_url)
                && !state.failed_covers.contains(&card.cover_url)
            {
                state.in_flight_covers.insert(card.cover_url.clone());
                state
                    .pending_intents
                    .push(UiIntent::RequestCover(card.cover_url.clone()));
            }
        }
    }

    fn apply_skeleton_size(cx: &mut Cx, card_widget: &WidgetRef, cover_h: f64) {
        let mut sk_cover = card_widget.view(cx, ids!(sk_cover));
        script_apply_eval!(cx, sk_cover, { height: #(cover_h) });
    }
}

impl Widget for FeedList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let interactive = scope
            .data
            .get::<AppState>()
            .is_some_and(|s| s.overlay == OverlayPage::None);

        if self.view.visible() && interactive {
            if self.error_retry_area != Area::Empty {
                if let Hit::FingerUp(fe) = event.hits(cx, self.error_retry_area) {
                    if fe.is_over && fe.was_tap() {
                        if let Some(state) = scope.data.get_mut::<AppState>() {
                            let ch = state.active_channel;
                            state.pending_intents.push(UiIntent::RetryChannel(ch));
                        }
                    }
                }
            }

            if self.drag_axis != DragAxis::Horizontal {
                for (area, card) in &self.card_hit_areas {
                    if *area != Area::Empty {
                        if let Hit::FingerUp(fe) = event.hits(cx, *area) {
                            if fe.is_over && fe.was_tap() {
                                if let Some(state) = scope.data.get_mut::<AppState>() {
                                    state.pending_intents.push(UiIntent::OpenVideo(card.clone()));
                                }
                                break;
                            }
                        }
                    }
                }
            }

            // Track vertical scroll direction to drive bottom search dock auto-hide.
            let rect = self.view.area().rect(cx);
            match event {
                Event::Scroll(se) => {
                    if rect.contains(se.abs) && se.scroll.y.abs() > 2.0 {
                        if let Some(state) = scope.data.get_mut::<AppState>() {
                            state
                                .pending_intents
                                .push(UiIntent::FeedScrollDelta(se.scroll.y));
                        }
                    }
                }
                Event::TouchUpdate(te) => {
                    if let Some(touch) = te.touches.first() {
                        match touch.state {
                            TouchState::Start => {
                                if rect.contains(touch.abs) {
                                    self.drag_start = Some(touch.abs);
                                    self.last_drag_y = Some(touch.abs.y);
                                    self.drag_axis = DragAxis::None;
                                }
                            }
                            TouchState::Move => {
                                if let Some(start) = self.drag_start {
                                    let dx = touch.abs.x - start.x;
                                    let dy_total = touch.abs.y - start.y;
                                    if self.drag_axis == DragAxis::None
                                        && (dx.abs() > 14.0 || dy_total.abs() > 14.0)
                                    {
                                        self.drag_axis = if dx.abs() > dy_total.abs() * 1.5 {
                                            DragAxis::Horizontal
                                        } else {
                                            DragAxis::Vertical
                                        };
                                    }
                                    if self.drag_axis == DragAxis::Vertical {
                                        if let Some(prev_y) = self.last_drag_y {
                                            let step_dy = prev_y - touch.abs.y;
                                            if step_dy.abs() > 6.0 {
                                                if let Some(state) =
                                                    scope.data.get_mut::<AppState>()
                                                {
                                                    state
                                                        .pending_intents
                                                        .push(UiIntent::FeedScrollDelta(step_dy));
                                                }
                                                self.last_drag_y = Some(touch.abs.y);
                                            }
                                        }
                                    }
                                }
                            }
                            TouchState::Stop => {
                                self.drag_start = None;
                                self.last_drag_y = None;
                                self.drag_axis = DragAxis::None;
                            }
                            _ => {}
                        }
                    }
                }
                Event::MouseDown(me) => {
                    if rect.contains(me.abs) {
                        self.drag_start = Some(me.abs);
                        self.last_drag_y = Some(me.abs.y);
                        self.drag_axis = DragAxis::None;
                    }
                }
                Event::MouseMove(me) => {
                    if let Some(start) = self.drag_start {
                        let dx = me.abs.x - start.x;
                        let dy_total = me.abs.y - start.y;
                        if self.drag_axis == DragAxis::None
                            && (dx.abs() > 14.0 || dy_total.abs() > 14.0)
                        {
                            self.drag_axis = if dx.abs() > dy_total.abs() * 1.5 {
                                DragAxis::Horizontal
                            } else {
                                DragAxis::Vertical
                            };
                        }
                    }
                }
                Event::MouseUp(_) => {
                    self.drag_start = None;
                    self.last_drag_y = None;
                    self.drag_axis = DragAxis::None;
                }
                _ => {}
            }
        }

        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let Some(state) = scope.data.get_mut::<AppState>() else {
            return self.view.draw_walk(cx, scope, walk);
        };

        let cover_h = state.card_cover_height;
        let height_changed = (self.last_cover_h - cover_h).abs() > 0.5;
        if height_changed {
            self.last_cover_h = cover_h;
            self.sized_rows.clear();
        }

        let channel = state.active_channel;
        let feed_len = state.feed(channel).cards.len();
        let has_error = state.feed(channel).error.is_some();
        let error_msg = state.feed(channel).error.clone();
        let loading = state.feed(channel).loading;
        let has_more = state.feed(channel).has_more;

        let err_rows = usize::from(has_error);
        let content_rows = if feed_len > 0 {
            feed_len.div_ceil(2)
        } else if loading {
            4
        } else {
            0
        };
        let total_rows = 1 + err_rows + content_rows + 1;

        self.error_retry_area = Area::Empty;
        self.card_hit_areas.clear();

        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, total_rows);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id == 0 {
                        let item = list.item(cx, item_id, id!(TopSpacer));
                        item.draw_all_unscoped(cx);
                    } else if has_error && item_id == 1 {
                        let item = list.item(cx, item_id, id!(ErrorBar));
                        let err_lbl = item.label(cx, ids!(error_label));
                        let retry_btn = item.view(cx, ids!(retry_btn));
                        if let Some(msg) = &error_msg {
                            let short = truncate_display_width(&strip_middle_dots(msg), 34);
                            err_lbl.set_text(cx, &short);
                        }
                        item.draw_all_unscoped(cx);
                        self.error_retry_area = retry_btn.area();
                    } else if item_id < 1 + err_rows + content_rows {
                        let row_idx = item_id - 1 - err_rows;
                        if feed_len == 0 && loading {
                            let item = list.item(cx, item_id, id!(DualSkeletonRow));
                            self.sized_rows.entry(item_id).or_insert_with(|| {
                                let sk_left = item.widget(cx, ids!(sk_left));
                                let sk_right = item.widget(cx, ids!(sk_right));
                                Self::apply_skeleton_size(cx, &sk_left, cover_h);
                                Self::apply_skeleton_size(cx, &sk_right, cover_h);
                                true
                            });
                            item.draw_all_unscoped(cx);
                        } else {
                            let item = list.item(cx, item_id, id!(DualCardRow));
                            let need_resize = !self.sized_rows.contains_key(&item_id);
                            let left_idx = row_idx * 2;
                            let right_idx = left_idx + 1;
                            let left_card = state.feed(channel).cards.get(left_idx).cloned();
                            let right_card = state.feed(channel).cards.get(right_idx).cloned();

                            let left_widget = item.widget(cx, ids!(left_card));
                            let left_content = left_widget.view(cx, ids!(card_content));
                            if let Some(card) = &left_card {
                                self.populate_card(
                                    cx,
                                    &left_widget,
                                    card,
                                    state,
                                    cover_h,
                                    need_resize,
                                );
                            } else {
                                left_content.set_visible(cx, false);
                            }

                            let right_widget = item.widget(cx, ids!(right_card));
                            let right_content = right_widget.view(cx, ids!(card_content));
                            if let Some(card) = &right_card {
                                self.populate_card(
                                    cx,
                                    &right_widget,
                                    card,
                                    state,
                                    cover_h,
                                    need_resize,
                                );
                            } else {
                                right_content.set_visible(cx, false);
                            }

                            if need_resize {
                                self.sized_rows.insert(item_id, true);
                            }
                            item.draw_all_unscoped(cx);

                            if let Some(card) = left_card {
                                self.card_hit_areas.push((left_content.area(), card));
                            }
                            if let Some(card) = right_card {
                                self.card_hit_areas.push((right_content.area(), card));
                            }

                            if row_idx + 2 >= content_rows && has_more && !loading {
                                state.pending_intents.push(UiIntent::LoadMore(channel));
                            }
                        }
                    } else {
                        let item = list.item(cx, item_id, id!(FooterSpacer));
                        item.draw_all_unscoped(cx);
                    }
                }
            }
        }

        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct SearchResultList {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    hit_areas: Vec<(Area, FeedCard)>,
}

impl Widget for SearchResultList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.view.visible() {
            for (area, card) in &self.hit_areas {
                if *area != Area::Empty {
                    if let Hit::FingerUp(fe) = event.hits(cx, *area) {
                        if fe.is_over && fe.was_tap() {
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state.pending_intents.push(UiIntent::OpenVideo(card.clone()));
                            }
                            break;
                        }
                    }
                }
            }
        }
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if !self.view.visible() {
            return DrawStep::done();
        }
        let Some(state) = scope.data.get_mut::<AppState>() else {
            return self.view.draw_walk(cx, scope, walk);
        };

        let items = state.search.results.clone();
        let total = items.len() + 1;
        self.hit_areas.clear();

        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, total);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if let Some(card) = items.get(item_id) {
                        let row = list.item(cx, item_id, id!(CompactVideoRow));
                        let title = truncate_display_width(&strip_middle_dots(&card.title), 36);
                        row.label(cx, ids!(row_title)).set_text(cx, &title);
                        let up = truncate_display_width(&strip_middle_dots(&card.up_name), 20);
                        row.label(cx, ids!(row_up)).set_text(cx, &up);
                        let views = format!("{} 次观看", format_count_cn(card.view_count));
                        row.label(cx, ids!(row_views)).set_text(cx, &views);
                        let dur = if card.is_live {
                            "LIVE".to_string()
                        } else {
                            format_duration(card.duration_secs)
                        };
                        row.label(cx, ids!(row_dur_label)).set_text(cx, &dur);

                        let placeholder = row.view(cx, ids!(row_placeholder));
                        let img_ref = row.image(cx, ids!(row_cover_img));
                        if let Some(tex) = state.covers.get(&card.cover_url).cloned() {
                            placeholder.set_visible(cx, false);
                            img_ref.set_visible(cx, true);
                            if let Some(mut img) = img_ref.borrow_mut() {
                                img.set_texture(Some(tex.main), 0);
                            }
                        } else {
                            placeholder.set_visible(cx, true);
                            img_ref.set_visible(cx, false);
                            if !card.cover_url.is_empty()
                                && !state.in_flight_covers.contains(&card.cover_url)
                                && !state.failed_covers.contains(&card.cover_url)
                            {
                                state.in_flight_covers.insert(card.cover_url.clone());
                                state
                                    .pending_intents
                                    .push(UiIntent::RequestCover(card.cover_url.clone()));
                            }
                        }

                        row.draw_all_unscoped(cx);
                        self.hit_areas.push((row.view(cx, ids!(row_inner)).area(), card.clone()));
                    } else {
                        let footer = list.item(cx, item_id, id!(FooterSpacer));
                        footer.draw_all_unscoped(cx);
                    }
                }
            }
        }

        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct CommentList {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    like_areas: Vec<(Area, u64)>,
    #[rust]
    reply_areas: Vec<(Area, u64)>,
}

impl Widget for CommentList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.view.visible() {
            for (area, rpid) in &self.like_areas {
                if *area != Area::Empty {
                    if let Hit::FingerUp(fe) = event.hits(cx, *area) {
                        if fe.is_over && fe.was_tap() {
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state
                                    .pending_intents
                                    .push(UiIntent::ToggleLikeComment(*rpid));
                            }
                            break;
                        }
                    }
                }
            }
            for (area, rpid) in &self.reply_areas {
                if *area != Area::Empty {
                    if let Hit::FingerUp(fe) = event.hits(cx, *area) {
                        if fe.is_over && fe.was_tap() {
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state
                                    .pending_intents
                                    .push(UiIntent::OpenNestedReplies(*rpid));
                            }
                            break;
                        }
                    }
                }
            }
        }
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if !self.view.visible() {
            return DrawStep::done();
        }
        let Some(state) = scope.data.get::<AppState>() else {
            return self.view.draw_walk(cx, scope, walk);
        };

        let comments: Vec<CommentItem> = state.player.comments.clone();
        let total = comments.len() + 1;
        self.like_areas.clear();
        self.reply_areas.clear();

        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, total);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if let Some(comment) = comments.get(item_id) {
                        let row = list.item(cx, item_id, id!(CommentRow));
                        let initial = comment
                            .uname
                            .chars()
                            .next()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "友".to_string());
                        row.label(cx, ids!(c_initial)).set_text(cx, &initial);
                        row.label(cx, ids!(c_author))
                            .set_text(cx, &strip_middle_dots(&comment.uname));
                        row.label(cx, ids!(c_body))
                            .set_text(cx, &strip_middle_dots(&comment.message));
                        let likes = format!("赞 {}", format_count_cn(comment.like_count));
                        row.label(cx, ids!(c_like_label)).set_text(cx, &likes);

                        let reply_count = comment.reply_count.max(comment.sub_replies.len() as u64);
                        let reply_wrap = row.view(cx, ids!(c_reply_wrap));
                        let reply_btn = row.view(cx, ids!(c_reply_btn));
                        if reply_count > 0 {
                            reply_wrap.set_visible(cx, true);
                            let txt = format!("查看 {reply_count} 条回复 ›");
                            row.label(cx, ids!(c_reply_label)).set_text(cx, &txt);
                        } else {
                            reply_wrap.set_visible(cx, false);
                        }

                        let like_btn = row.view(cx, ids!(c_like_btn));
                        row.draw_all_unscoped(cx);
                        self.like_areas.push((like_btn.area(), comment.rpid));
                        if reply_count > 0 {
                            self.reply_areas.push((reply_btn.area(), comment.rpid));
                        }
                    } else {
                        let footer = list.item(cx, item_id, id!(FooterSpacer));
                        footer.draw_all_unscoped(cx);
                    }
                }
            }
        }

        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct NestedReplyList {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    like_areas: Vec<(Area, u64)>,
}

impl Widget for NestedReplyList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.view.visible() {
            for (area, rpid) in &self.like_areas {
                if *area != Area::Empty {
                    if let Hit::FingerUp(fe) = event.hits(cx, *area) {
                        if fe.is_over && fe.was_tap() {
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state
                                    .pending_intents
                                    .push(UiIntent::ToggleLikeComment(*rpid));
                            }
                            break;
                        }
                    }
                }
            }
        }
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if !self.view.visible() {
            return DrawStep::done();
        }
        let Some(state) = scope.data.get::<AppState>() else {
            return self.view.draw_walk(cx, scope, walk);
        };

        let replies: Vec<CommentItem> = state.player.nested_replies.clone();
        let total = replies.len() + 1;
        self.like_areas.clear();

        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, total);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if let Some(comment) = replies.get(item_id) {
                        let row = list.item(cx, item_id, id!(CommentRow));
                        let initial = comment
                            .uname
                            .chars()
                            .next()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "友".to_string());
                        row.label(cx, ids!(c_initial)).set_text(cx, &initial);
                        row.label(cx, ids!(c_author))
                            .set_text(cx, &strip_middle_dots(&comment.uname));
                        row.label(cx, ids!(c_body))
                            .set_text(cx, &strip_middle_dots(&comment.message));
                        let likes = format!("赞 {}", format_count_cn(comment.like_count));
                        row.label(cx, ids!(c_like_label)).set_text(cx, &likes);
                        row.view(cx, ids!(c_reply_wrap)).set_visible(cx, false);

                        let like_btn = row.view(cx, ids!(c_like_btn));
                        row.draw_all_unscoped(cx);
                        self.like_areas.push((like_btn.area(), comment.rpid));
                    } else {
                        let footer = list.item(cx, item_id, id!(FooterSpacer));
                        footer.draw_all_unscoped(cx);
                    }
                }
            }
        }

        DrawStep::done()
    }
}
