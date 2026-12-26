// Lan mobile client Metro UI v3 OLED pure-black tokens & Source Han Sans SC weights.
// Pure OLED #x000000 only — zero light mode, zero drop shadows, zero gray rounded card boxes.
// SPDX-License-Identifier: GPL-3.0-only

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*

    // Source Han Sans SC explicit weight ladder (Colab / Android / iOS fallback chain).
    mod.themes.lan_font_extralight = TextStyle {
        font_family: FontFamily {
            shs := FontMember { system: "Source Han Sans SC" weight: 200.0 asc: 0.0 desc: 0.0 }
            noto := FontMember { system: "Noto Sans CJK SC" weight: 200.0 asc: 0.0 desc: 0.0 }
            pf := FontMember { system: "PingFang SC" weight: 200.0 asc: 0.0 desc: 0.0 }
            sys := FontMember { system: "system-ui" weight: 200.0 asc: 0.0 desc: 0.0 }
        }
        font_size: 38.0
        line_spacing: 1.05
    }

    mod.themes.lan_font_light = TextStyle {
        font_family: FontFamily {
            shs := FontMember { system: "Source Han Sans SC" weight: 300.0 asc: 0.0 desc: 0.0 }
            noto := FontMember { system: "Noto Sans CJK SC" weight: 300.0 asc: 0.0 desc: 0.0 }
            pf := FontMember { system: "PingFang SC" weight: 300.0 asc: 0.0 desc: 0.0 }
            sys := FontMember { system: "system-ui" weight: 300.0 asc: 0.0 desc: 0.0 }
        }
        font_size: 38.0
        line_spacing: 1.05
    }

    mod.themes.lan_font_regular = TextStyle {
        font_family: FontFamily {
            shs := FontMember { system: "Source Han Sans SC" weight: 400.0 asc: 0.0 desc: 0.0 }
            noto := FontMember { system: "Noto Sans CJK SC" weight: 400.0 asc: 0.0 desc: 0.0 }
            pf := FontMember { system: "PingFang SC" weight: 400.0 asc: 0.0 desc: 0.0 }
            sys := FontMember { system: "system-ui" weight: 400.0 asc: 0.0 desc: 0.0 }
        }
        font_size: 13.5
        line_spacing: 1.32
    }

    mod.themes.lan_font_medium = TextStyle {
        font_family: FontFamily {
            shs := FontMember { system: "Source Han Sans SC" weight: 500.0 asc: 0.0 desc: 0.0 }
            noto := FontMember { system: "Noto Sans CJK SC" weight: 500.0 asc: 0.0 desc: 0.0 }
            pf := FontMember { system: "PingFang SC" weight: 500.0 asc: 0.0 desc: 0.0 }
            sys := FontMember { system: "system-ui" weight: 500.0 asc: 0.0 desc: 0.0 }
        }
        font_size: 13.5
        line_spacing: 1.24
    }

    mod.themes.lan_font_bold = TextStyle {
        font_family: FontFamily {
            shs := FontMember { system: "Source Han Sans SC" weight: 700.0 asc: 0.0 desc: 0.0 }
            noto := FontMember { system: "Noto Sans CJK SC" weight: 700.0 asc: 0.0 desc: 0.0 }
            pf := FontMember { system: "PingFang SC" weight: 700.0 asc: 0.0 desc: 0.0 }
            sys := FontMember { system: "system-ui" weight: 700.0 asc: 0.0 desc: 0.0 }
        }
        font_size: 11.0
        line_spacing: 1.05
    }

    mod.themes.lan_v3 = {
        oled: #x000000
        sheet: #x0A0B0D
        elevated: #x0D0F13
        cyan: #x1BA1E2
        cyan_sheen: #x38BDF8
        live_crimson: #xE53935
        text_pure: #xFFFFFF
        text_primary: #xF3F5F8
        text_secondary: #x9EA4AE
        text_subtle: #x7A808A
        text_muted: #x575C66
        text_pivot_idle: #x474B52
        hairline: #x242830
        hairline_soft: #x1F232B
        hairline_strong: #x575D68
        transparent: #x00000000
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

#[allow(dead_code)]
pub mod palette {
    use super::{rgba_hex, Vec4f};

    pub const OLED: Vec4f = rgba_hex(0x000000FF);
    pub const SHEET: Vec4f = rgba_hex(0x0A0B0DFF);
    pub const ELEVATED: Vec4f = rgba_hex(0x0D0F13FF);
    pub const CYAN: Vec4f = rgba_hex(0x1BA1E2FF);
    pub const CYAN_SHEEN: Vec4f = rgba_hex(0x38BDF8FF);
    pub const LIVE_CRIMSON: Vec4f = rgba_hex(0xE53935FF);
    pub const TEXT_PURE: Vec4f = rgba_hex(0xFFFFFFFF);
    pub const TEXT_PRIMARY: Vec4f = rgba_hex(0xF3F5F8FF);
    pub const TEXT_SECONDARY: Vec4f = rgba_hex(0x9EA4AEFF);
    pub const TEXT_SUBTLE: Vec4f = rgba_hex(0x7A808AFF);
    pub const TEXT_MUTED: Vec4f = rgba_hex(0x575C66FF);
    pub const TEXT_PIVOT_IDLE: Vec4f = rgba_hex(0x474B52FF);
    pub const HAIRLINE: Vec4f = rgba_hex(0x242830FF);
    pub const HAIRLINE_SOFT: Vec4f = rgba_hex(0x1F232BFF);
    pub const HAIRLINE_STRONG: Vec4f = rgba_hex(0x575D68FF);
    pub const SWITCH_BORDER_IDLE: Vec4f = rgba_hex(0xFFFFFFB8);
    pub const TRANSPARENT: Vec4f = rgba_hex(0x00000000);
    pub const ERROR: Vec4f = rgba_hex(0xE57373FF);
}
