// Reusable Makepad 2.0 widgets, custom SVG Vector icons, GPU rounded cover mask,
// and frameless dual-column FeedList (PortalList + Metro Pivot swipe bounce).
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

use bili_core::api::discover::{format_count_cn, format_duration, FeedCard};
use makepad_widgets::image_cache::ImageCacheImpl;
use makepad_widgets::makepad_platform::event::TouchState;
use makepad_widgets::*;

use crate::state::{truncate_display_width, AppState, UiIntent};
use crate::theme::ThemeMode;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Custom vector icons (dual dark/light variants guarantee WCAG AA contrast in both themes).
    mod.widgets.IconDiscoverActiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M16.2 7.8l-2.1 6.3-6.3 2.1 2.1-6.3z" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconDiscoverInactiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M16.2 7.8l-2.1 6.3-6.3 2.1 2.1-6.3z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconDiscoverActiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M16.2 7.8l-2.1 6.3-6.3 2.1 2.1-6.3z" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconDiscoverInactiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M16.2 7.8l-2.1 6.3-6.3 2.1 2.1-6.3z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    mod.widgets.IconDynamicActiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M19 17v4M17 19h4" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" }
    }
    mod.widgets.IconDynamicInactiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M19 17v4M17 19h4" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" }
    }
    mod.widgets.IconDynamicActiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M19 17v4M17 19h4" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" }
    }
    mod.widgets.IconDynamicInactiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M19 17v4M17 19h4" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" }
    }

    mod.widgets.IconLibraryActiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M4 6h16v13H4z" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M7 3h10" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" }
        Path { d: "M10 9.5l5 3-5 3z" fill: false stroke: #x7CA3D1 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconLibraryInactiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M4 6h16v13H4z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M7 3h10" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" }
        Path { d: "M10 9.5l5 3-5 3z" fill: false stroke: #x9499A3 stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconLibraryActiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M4 6h16v13H4z" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M7 3h10" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" }
        Path { d: "M10 9.5l5 3-5 3z" fill: false stroke: #x3A5F8A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconLibraryInactiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M4 6h16v13H4z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M7 3h10" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" }
        Path { d: "M10 9.5l5 3-5 3z" fill: false stroke: #x5A5F6A stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    mod.widgets.IconProfileActiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M5 20a7 7 0 0 1 14 0" fill: false stroke: #x7CA3D1 stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconProfileInactiveDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M5 20a7 7 0 0 1 14 0" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconProfileActiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M5 20a7 7 0 0 1 14 0" fill: false stroke: #x3A5F8A stroke_width: 1.9 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconProfileInactiveLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M5 20a7 7 0 0 1 14 0" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    mod.widgets.IconSearchDark = Vector {
        width: 18 height: 18 viewbox: vec4(0 0 24 24)
        Path { d: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M21 21l-4.35-4.35" fill: false stroke: #x9499A3 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconSearchLight = Vector {
        width: 18 height: 18 viewbox: vec4(0 0 24 24)
        Path { d: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M21 21l-4.35-4.35" fill: false stroke: #x5A5F6A stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    mod.widgets.IconSettingsDark = Vector {
        width: 20 height: 20 viewbox: vec4(0 0 24 24)
        Path { d: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z" fill: false stroke: #x9499A3 stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M12 3v2M12 19v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M3 12h2M19 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" fill: false stroke: #x9499A3 stroke_width: 1.7 stroke_linecap: "round" }
    }
    mod.widgets.IconSettingsLight = Vector {
        width: 20 height: 20 viewbox: vec4(0 0 24 24)
        Path { d: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z" fill: false stroke: #x5A5F6A stroke_width: 1.7 stroke_linecap: "round" stroke_linejoin: "round" }
        Path { d: "M12 3v2M12 19v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M3 12h2M19 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" fill: false stroke: #x5A5F6A stroke_width: 1.7 stroke_linecap: "round" }
    }

    mod.widgets.IconBackDark = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M15 18l-6-6 6-6" fill: false stroke: #xECEDF0 stroke_width: 2.0 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconBackLight = Vector {
        width: 22 height: 22 viewbox: vec4(0 0 24 24)
        Path { d: "M15 18l-6-6 6-6" fill: false stroke: #x141518 stroke_width: 2.0 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    mod.widgets.IconChevronDark = Vector {
        width: 16 height: 16 viewbox: vec4(0 0 24 24)
        Path { d: "M9 18l6-6-6-6" fill: false stroke: #x686D78 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }
    mod.widgets.IconChevronLight = Vector {
        width: 16 height: 16 viewbox: vec4(0 0 24 24)
        Path { d: "M9 18l6-6-6-6" fill: false stroke: #x767B85 stroke_width: 1.8 stroke_linecap: "round" stroke_linejoin: "round" }
    }

    // GPU rounded-corner cutout mask placed between cover Images and overlay corner badges.
    mod.widgets.CornerMask = View {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            color: #x000000
            radius: uniform(6.0)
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
                height: 114
                flow: Overlay
                clip_x: true
                clip_y: true

                cover_placeholder := SolidView {
                    width: Fill
                    height: Fill
                    show_bg: true
                    draw_bg.color: #x141518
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
                    draw_bg.color: #x090C1070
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

                corner_mask := mod.widgets.CornerMask {}

                badge_layer := View {
                    width: Fill
                    height: Fill
                    flow: Down
                    align: Align { x: 0.0 y: 1.0 }
                    padding: 5

                    badge_row := View {
                        width: Fill
                        height: Fit
                        flow: Right
                        align: Align { x: 0.0 y: 0.5 }

                        play_badge := RoundedView {
                            width: Fit
                            height: Fit
                            padding: Inset { left: 5 right: 5 top: 2 bottom: 2 }
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x090C10CC
                            draw_bg.border_radius: 3.0

                            play_label := Label {
                                width: Fit
                                height: Fit
                                draw_text +: {
                                    color: #xECEDF0
                                    text_style +: { font_size: 10.0 }
                                }
                                text: ""
                            }
                        }

                        View { width: Fill height: 1 }

                        dur_badge := RoundedView {
                            width: Fit
                            height: Fit
                            padding: Inset { left: 5 right: 5 top: 2 bottom: 2 }
                            show_bg: true
                            new_batch: true
                            draw_bg.color: #x090C10CC
                            draw_bg.border_radius: 3.0

                            dur_label := Label {
                                width: Fit
                                height: Fit
                                draw_text +: {
                                    color: #xECEDF0
                                    text_style +: { font_size: 10.0 }
                                }
                                text: ""
                            }
                        }
                    }
                }
            }

            title_label := Label {
                width: Fill
                height: Fit
                margin: Inset { top: 6 left: 1 right: 1 bottom: 0 }
                draw_text +: {
                    color: #xECEDF0
                    text_style +: { font_size: 13.0 }
                }
                text: ""
            }

            meta_row := View {
                width: Fill
                height: Fit
                flow: Right
                align: Align { x: 0.0 y: 0.5 }
                margin: Inset { top: 4 left: 1 right: 1 bottom: 0 }

                up_label := Label {
                    width: Fill
                    height: Fit
                    draw_text +: {
                        color: #x9499A3
                        text_style +: { font_size: 11.5 }
                    }
                    text: ""
                }

                count_label := Label {
                    width: Fit
                    height: Fit
                    margin: Inset { left: 6 right: 0 top: 0 bottom: 0 }
                    draw_text +: {
                        color: #x9499A3
                        text_style +: { font_size: 11.5 }
                    }
                    text: ""
                }
            }
        }
    }

    mod.widgets.VideoSkeletonCard = View {
        width: Fill
        height: Fit
        flow: Down

        sk_cover := RoundedView {
            width: Fill
            height: 114
            show_bg: true
            draw_bg.color: #x141518
            draw_bg.border_radius: 6.0
        }
        sk_line1 := RoundedView {
            width: Fill
            height: 12
            margin: Inset { top: 8 right: 10 left: 0 bottom: 0 }
            show_bg: true
            draw_bg.color: #x141518
            draw_bg.border_radius: 4.0
        }
        sk_line2 := RoundedView {
            width: 110
            height: 10
            margin: Inset { top: 6 left: 0 right: 0 bottom: 0 }
            show_bg: true
            draw_bg.color: #x0D0E10
            draw_bg.border_radius: 4.0
        }
    }

    mod.widgets.DualCardRow = View {
        width: Fill
        height: Fit
        flow: Right
        padding: Inset { left: 8 right: 8 top: 0 bottom: 14 }
        spacing: 8

        left_card := mod.widgets.VideoCard {}
        right_card := mod.widgets.VideoCard {}
    }

    mod.widgets.DualSkeletonRow = View {
        width: Fill
        height: Fit
        flow: Right
        padding: Inset { left: 8 right: 8 top: 0 bottom: 14 }
        spacing: 8

        sk_left := mod.widgets.VideoSkeletonCard {}
        sk_right := mod.widgets.VideoSkeletonCard {}
    }

    mod.widgets.ErrorBar = View {
        width: Fill
        height: Fit
        padding: Inset { left: 8 right: 8 top: 4 bottom: 10 }

        error_box := RoundedView {
            width: Fill
            height: Fit
            flow: Right
            align: Align { x: 0.0 y: 0.5 }
            padding: Inset { left: 12 right: 10 top: 8 bottom: 8 }
            show_bg: true
            new_batch: true
            draw_bg.color: #x141518
            draw_bg.border_color: #x262930
            draw_bg.border_size: 1.0
            draw_bg.border_radius: 8.0

            error_label := Label {
                width: Fill
                height: Fit
                draw_text +: {
                    color: #xE06C6C
                    text_style +: { font_size: 12.5 }
                }
                text: "加载失败，请检查网络后重试"
            }

            retry_btn := RoundedView {
                width: Fit
                height: Fit
                padding: Inset { left: 12 right: 12 top: 6 bottom: 6 }
                margin: Inset { left: 8 right: 0 top: 0 bottom: 0 }
                show_bg: true
                new_batch: true
                draw_bg.color: #x1B1D22
                draw_bg.border_color: #x262930
                draw_bg.border_size: 1.0
                draw_bg.border_radius: 6.0

                retry_label := Label {
                    width: Fit
                    height: Fit
                    draw_text +: {
                        color: #xECEDF0
                        text_style +: { font_size: 12.0 }
                    }
                    text: "重试"
                }
            }
        }
    }

    mod.widgets.FooterSpacer = View {
        width: Fill
        height: 12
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

            ErrorBar := mod.widgets.ErrorBar {}
            DualCardRow := mod.widgets.DualCardRow {}
            DualSkeletonRow := mod.widgets.DualSkeletonRow {}
            FooterSpacer := mod.widgets.FooterSpacer {}
        }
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
    drag_start: Option<Vec2d>,
    #[rust]
    drag_axis: DragAxis,
    #[rust]
    last_theme: Option<ThemeMode>,
    #[rust]
    last_cover_h: f64,
    #[rust]
    themed_rows: HashMap<(usize, bool), ThemeMode>,
    #[rust]
    error_retry_area: Area,
}

impl FeedList {
    fn populate_card(
        &mut self,
        cx: &mut Cx,
        card_widget: &WidgetRef,
        card: &FeedCard,
        state: &mut AppState,
        apply_theme: bool,
        cover_h: f64,
        height_changed: bool,
    ) {
        let pal = state.theme.palette();
        let content = card_widget.view(cx, ids!(card_content));
        content.set_visible(cx, true);

        if height_changed {
            let mut cover_box = content.view(cx, ids!(cover_box));
            script_apply_eval!(cx, cover_box, { height: #(cover_h) });
        }

        if apply_theme {
            let mut placeholder = content.view(cx, ids!(cover_placeholder));
            script_apply_eval!(cx, placeholder, {
                draw_bg +: { color: #(pal.surface_container) }
            });
            let mut mask = content.view(cx, ids!(corner_mask));
            script_apply_eval!(cx, mask, {
                draw_bg +: { color: #(pal.surface) }
            });
            let mut title_lbl = content.label(cx, ids!(title_label));
            script_apply_eval!(cx, title_lbl, {
                draw_text +: { color: #(pal.on_surface) }
            });
            let mut up_lbl = content.label(cx, ids!(up_label));
            script_apply_eval!(cx, up_lbl, {
                draw_text +: { color: #(pal.on_surface_variant) }
            });
            let mut count_lbl = content.label(cx, ids!(count_label));
            script_apply_eval!(cx, count_lbl, {
                draw_text +: { color: #(pal.on_surface_variant) }
            });
        }

        // Titles: natural Makepad wrapping capped to <= 2 lines without manual '\n'.
        let max_title_units = if state.viewport_width <= 370.0 {
            36
        } else {
            40
        };
        let display_title = truncate_display_width(&card.title, max_title_units);
        content
            .label(cx, ids!(title_label))
            .set_text(cx, &display_title);

        let up_text = truncate_display_width(&card.up_name, 14);
        content.label(cx, ids!(up_label)).set_text(cx, &up_text);

        let metric_value = if card.is_live {
            card.online_count
        } else {
            card.view_count
        };
        let metric_text = format_count_cn(metric_value);
        content
            .label(cx, ids!(count_label))
            .set_text(cx, &metric_text);

        content
            .label(cx, ids!(play_label))
            .set_text(cx, &metric_text);

        let mut dur_badge = content.view(cx, ids!(dur_badge));
        let dur_text = if card.is_live {
            script_apply_eval!(cx, dur_badge, {
                draw_bg +: { color: #(pal.badge_live) }
            });
            "直播".to_string()
        } else {
            script_apply_eval!(cx, dur_badge, {
                draw_bg +: { color: #(pal.badge_bg) }
            });
            format_duration(card.duration_secs)
        };
        content.label(cx, ids!(dur_label)).set_text(cx, &dur_text);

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

    fn apply_skeleton_theme(
        cx: &mut Cx,
        card_widget: &WidgetRef,
        theme: ThemeMode,
        cover_h: f64,
        height_changed: bool,
    ) {
        let pal = theme.palette();
        let mut sk_cover = card_widget.view(cx, ids!(sk_cover));
        let mut sk_line1 = card_widget.view(cx, ids!(sk_line1));
        let mut sk_line2 = card_widget.view(cx, ids!(sk_line2));
        if height_changed {
            script_apply_eval!(cx, sk_cover, { height: #(cover_h) });
        }
        script_apply_eval!(cx, sk_cover, {
            draw_bg +: { color: #(pal.surface_container) }
        });
        script_apply_eval!(cx, sk_line1, {
            draw_bg +: { color: #(pal.surface_container) }
        });
        script_apply_eval!(cx, sk_line2, {
            draw_bg +: { color: #(pal.surface_container_low) }
        });
    }
}

impl Widget for FeedList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.view.visible() {
            // Handle retry tap inside inline ErrorBar.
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

            // Passive horizontal swipe detection for Metro Pivot channel switching
            // and damped overscroll bounce (never starves PortalList vertical scrolling).
            let rect = self.view.area().rect(cx);
            match event {
                Event::TouchUpdate(te) => {
                    if let Some(touch) = te.touches.first() {
                        match touch.state {
                            TouchState::Start => {
                                if rect.contains(touch.abs) {
                                    self.drag_start = Some(touch.abs);
                                    self.drag_axis = DragAxis::None;
                                }
                            }
                            TouchState::Move => {
                                if let Some(start) = self.drag_start {
                                    let dx = touch.abs.x - start.x;
                                    let dy = touch.abs.y - start.y;
                                    if self.drag_axis == DragAxis::None
                                        && (dx.abs() > 14.0 || dy.abs() > 14.0)
                                    {
                                        self.drag_axis = if dx.abs() > dy.abs() * 1.35 {
                                            DragAxis::Horizontal
                                        } else {
                                            DragAxis::Vertical
                                        };
                                    }
                                    if self.drag_axis == DragAxis::Horizontal {
                                        if let Some(state) = scope.data.get_mut::<AppState>() {
                                            state
                                                .pending_intents
                                                .push(UiIntent::SwipeChannelDelta(dx));
                                        }
                                    }
                                }
                            }
                            TouchState::Stop => {
                                if self.drag_axis == DragAxis::Horizontal {
                                    if let Some(start) = self.drag_start {
                                        let dx = touch.abs.x - start.x;
                                        if let Some(state) = scope.data.get_mut::<AppState>() {
                                            state
                                                .pending_intents
                                                .push(UiIntent::SwipeChannelCommit(dx));
                                        }
                                    }
                                }
                                self.drag_start = None;
                                self.drag_axis = DragAxis::None;
                            }
                            _ => {}
                        }
                    }
                }
                Event::MouseDown(me) => {
                    if rect.contains(me.abs) {
                        self.drag_start = Some(me.abs);
                        self.drag_axis = DragAxis::None;
                    }
                }
                Event::MouseMove(me) => {
                    if let Some(start) = self.drag_start {
                        let dx = me.abs.x - start.x;
                        let dy = me.abs.y - start.y;
                        if self.drag_axis == DragAxis::None && (dx.abs() > 14.0 || dy.abs() > 14.0) {
                            self.drag_axis = if dx.abs() > dy.abs() * 1.35 {
                                DragAxis::Horizontal
                            } else {
                                DragAxis::Vertical
                            };
                        }
                        if self.drag_axis == DragAxis::Horizontal {
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state.pending_intents.push(UiIntent::SwipeChannelDelta(dx));
                            }
                        }
                    }
                }
                Event::MouseUp(me) => {
                    if self.drag_axis == DragAxis::Horizontal {
                        if let Some(start) = self.drag_start {
                            let dx = me.abs.x - start.x;
                            if let Some(state) = scope.data.get_mut::<AppState>() {
                                state
                                    .pending_intents
                                    .push(UiIntent::SwipeChannelCommit(dx));
                            }
                        }
                    }
                    self.drag_start = None;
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

        let theme = state.theme;
        let pal = theme.palette();
        let cover_h = state.card_cover_height;
        let height_changed = (self.last_cover_h - cover_h).abs() > 0.5;
        if self.last_theme != Some(theme) {
            self.themed_rows.clear();
            self.last_theme = Some(theme);
        }
        if height_changed {
            self.last_cover_h = cover_h;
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
        let total_rows = err_rows + content_rows + 1;

        self.error_retry_area = Area::Empty;

        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, total_rows);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if has_error && item_id == 0 {
                        let item = list.item(cx, item_id, id!(ErrorBar));
                        let mut err_box = item.view(cx, ids!(error_box));
                        let mut err_lbl = item.label(cx, ids!(error_label));
                        let mut retry_btn = item.view(cx, ids!(retry_btn));
                        let mut retry_lbl = item.label(cx, ids!(retry_label));
                        script_apply_eval!(cx, err_box, {
                            draw_bg +: {
                                color: #(pal.surface_container)
                                border_color: #(pal.outline_variant)
                            }
                        });
                        script_apply_eval!(cx, err_lbl, {
                            draw_text +: { color: #(pal.error) }
                        });
                        script_apply_eval!(cx, retry_btn, {
                            draw_bg +: {
                                color: #(pal.surface_container_high)
                                border_color: #(pal.outline_variant)
                            }
                        });
                        script_apply_eval!(cx, retry_lbl, {
                            draw_text +: { color: #(pal.on_surface) }
                        });
                        if let Some(msg) = &error_msg {
                            let short = truncate_display_width(msg, 34);
                            err_lbl.set_text(cx, &short);
                        }
                        self.error_retry_area = retry_btn.area();
                        item.draw_all_unscoped(cx);
                    } else if item_id < err_rows + content_rows {
                        let row_idx = item_id - err_rows;
                        if feed_len == 0 && loading {
                            let key = (item_id, true);
                            let item = list.item(cx, item_id, id!(DualSkeletonRow));
                            let need_theme = self.themed_rows.get(&key) != Some(&theme);
                            let need_resize = height_changed || !self.themed_rows.contains_key(&key);
                            if need_theme || need_resize {
                                let sk_left = item.widget(cx, ids!(sk_left));
                                let sk_right = item.widget(cx, ids!(sk_right));
                                Self::apply_skeleton_theme(
                                    cx,
                                    &sk_left,
                                    theme,
                                    cover_h,
                                    need_resize,
                                );
                                Self::apply_skeleton_theme(
                                    cx,
                                    &sk_right,
                                    theme,
                                    cover_h,
                                    need_resize,
                                );
                                self.themed_rows.insert(key, theme);
                            }
                            item.draw_all_unscoped(cx);
                        } else {
                            let key = (item_id, false);
                            let item = list.item(cx, item_id, id!(DualCardRow));
                            let need_theme = self.themed_rows.get(&key) != Some(&theme);
                            let need_resize = height_changed || !self.themed_rows.contains_key(&key);
                            let left_idx = row_idx * 2;
                            let right_idx = left_idx + 1;
                            let left_card = state.feed(channel).cards.get(left_idx).cloned();
                            let right_card = state.feed(channel).cards.get(right_idx).cloned();

                            let left_widget = item.widget(cx, ids!(left_card));
                            if let Some(card) = &left_card {
                                self.populate_card(
                                    cx,
                                    &left_widget,
                                    card,
                                    state,
                                    need_theme,
                                    cover_h,
                                    need_resize,
                                );
                            } else {
                                left_widget
                                    .view(cx, ids!(card_content))
                                    .set_visible(cx, false);
                            }

                            let right_widget = item.widget(cx, ids!(right_card));
                            if let Some(card) = &right_card {
                                self.populate_card(
                                    cx,
                                    &right_widget,
                                    card,
                                    state,
                                    need_theme,
                                    cover_h,
                                    need_resize,
                                );
                            } else {
                                // Keep column width occupied so an odd trailing card stays left-aligned.
                                right_widget
                                    .view(cx, ids!(card_content))
                                    .set_visible(cx, false);
                            }

                            if need_theme {
                                self.themed_rows.insert(key, theme);
                            }
                            item.draw_all_unscoped(cx);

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
