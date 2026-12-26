// Lan mobile client OLED pure-black & cool-white MD3 semantic color tokens.
// SPDX-License-Identifier: GPL-3.0-only

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*

    mod.themes.lan_dark = {
        surface: #x000000
        surface_container_low: #x0D0E10
        surface_container: #x141518
        surface_container_high: #x1B1D22
        surface_container_highest: #x22242A
        on_surface: #xECEDF0
        on_surface_variant: #x9499A3
        outline: #x686D78
        outline_variant: #x262930
        primary: #x7CA3D1
        on_primary: #x000000
        primary_container: #x0C1015
        error: #xE06C6C
        badge_bg: #x090C10CC
        badge_live: #xB83B3B
        scrim: #x00000088
        portrait_scrim: #x090C1070
        transparent: #x00000000
        dragged_overlay: #xECEDF01F
    }

    mod.themes.lan_light = {
        surface: #xFFFFFF
        surface_container_low: #xF7F8FA
        surface_container: #xF2F3F5
        surface_container_high: #xEBEDF0
        surface_container_highest: #xE5E7EB
        on_surface: #x141518
        on_surface_variant: #x5A5F6A
        outline: #x767B85
        outline_variant: #xDCDFE4
        primary: #x3A5F8A
        on_primary: #xFFFFFF
        primary_container: #xEBEFF3
        error: #xB83B3B
        badge_bg: #x090C10CC
        badge_live: #xB83B3B
        scrim: #x00000066
        portrait_scrim: #x090C1060
        transparent: #x00000000
        dragged_overlay: #x14151829
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Dark => "OLED 纯黑深色",
            Self::Light => "冷白浅色",
        }
    }

    pub fn palette(self) -> LanPalette {
        match self {
            Self::Dark => LanPalette::dark(),
            Self::Light => LanPalette::light(),
        }
    }
}

pub const fn rgba_hex(hex: u32) -> Vec4f {
    Vec4f {
        x: ((hex >> 24) & 0xFF) as f32 / 255.0,
        y: ((hex >> 16) & 0xFF) as f32 / 255.0,
        z: ((hex >> 8) & 0xFF) as f32 / 255.0,
        w: (hex & 0xFF) as f32 / 255.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LanPalette {
    pub surface: Vec4f,
    pub surface_container_low: Vec4f,
    pub surface_container: Vec4f,
    pub surface_container_high: Vec4f,
    pub surface_container_highest: Vec4f,
    pub on_surface: Vec4f,
    pub on_surface_variant: Vec4f,
    pub outline: Vec4f,
    pub outline_variant: Vec4f,
    pub primary: Vec4f,
    pub on_primary: Vec4f,
    pub primary_container: Vec4f,
    pub error: Vec4f,
    pub badge_bg: Vec4f,
    pub badge_live: Vec4f,
    pub dragged_overlay_alpha: f32,
}

impl LanPalette {
    pub const fn dark() -> Self {
        Self {
            surface: rgba_hex(0x000000FF),
            surface_container_low: rgba_hex(0x0D0E10FF),
            surface_container: rgba_hex(0x141518FF),
            surface_container_high: rgba_hex(0x1B1D22FF),
            surface_container_highest: rgba_hex(0x22242AFF),
            on_surface: rgba_hex(0xECEDF0FF),
            on_surface_variant: rgba_hex(0x9499A3FF),
            outline: rgba_hex(0x686D78FF),
            outline_variant: rgba_hex(0x262930FF),
            primary: rgba_hex(0x7CA3D1FF),
            on_primary: rgba_hex(0x000000FF),
            primary_container: rgba_hex(0x0C1015FF),
            error: rgba_hex(0xE06C6CFF),
            badge_bg: rgba_hex(0x090C10CC),
            badge_live: rgba_hex(0xB83B3BFF),
            dragged_overlay_alpha: 0.12,
        }
    }

    pub const fn light() -> Self {
        Self {
            surface: rgba_hex(0xFFFFFFFF),
            surface_container_low: rgba_hex(0xF7F8FAFF),
            surface_container: rgba_hex(0xF2F3F5FF),
            surface_container_high: rgba_hex(0xEBEDF0FF),
            surface_container_highest: rgba_hex(0xE5E7EBFF),
            on_surface: rgba_hex(0x141518FF),
            on_surface_variant: rgba_hex(0x5A5F6AFF),
            outline: rgba_hex(0x767B85FF),
            outline_variant: rgba_hex(0xDCDFE4FF),
            primary: rgba_hex(0x3A5F8AFF),
            on_primary: rgba_hex(0xFFFFFFFF),
            primary_container: rgba_hex(0xEBEFF3FF),
            error: rgba_hex(0xB83B3BFF),
            badge_bg: rgba_hex(0x090C10CC),
            badge_live: rgba_hex(0xB83B3BFF),
            dragged_overlay_alpha: 0.16,
        }
    }

    pub fn dragged_overlay(self) -> Vec4f {
        Vec4f {
            x: self.on_surface.x,
            y: self.on_surface.y,
            z: self.on_surface.z,
            w: self.dragged_overlay_alpha,
        }
    }
}
