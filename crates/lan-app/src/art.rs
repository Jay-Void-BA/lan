// Deterministic pure-GPU procedural cover textures for offline demo / preview content.
// No network and no image files: atomic VecBGRAu8_32 textures generated at startup.
// SPDX-License-Identifier: GPL-3.0-only

use makepad_widgets::{Cx, Texture, TextureFormat, TextureUpdated};

pub const SEED_VIDEO_COUNT: usize = 8;
pub const SEED_POSTER_COUNT: usize = 6;

pub fn seed_video_key(idx: usize) -> String {
    format!("seed://video/{idx}")
}

pub fn seed_poster_key(idx: usize) -> String {
    format!("seed://poster/{idx}")
}

/// One dark editorial palette: deep background gradient + one accent channel.
struct Palette {
    bg: (u8, u8, u8),
    mid: (u8, u8, u8),
    accent: (u8, u8, u8),
}

const PALETTES: [Palette; 8] = [
    Palette { bg: (0x0E, 0x17, 0x22), mid: (0x14, 0x24, 0x34), accent: (0x1B, 0xA1, 0xE2) },
    Palette { bg: (0x1A, 0x10, 0x12), mid: (0x24, 0x18, 0x1B), accent: (0xE5, 0x39, 0x35) },
    Palette { bg: (0x0A, 0x17, 0x22), mid: (0x10, 0x2A, 0x3C), accent: (0x38, 0xBD, 0xF8) },
    Palette { bg: (0x24, 0x17, 0x10), mid: (0x32, 0x20, 0x16), accent: (0xD9, 0x8E, 0x46) },
    Palette { bg: (0x16, 0x18, 0x1C), mid: (0x1E, 0x22, 0x29), accent: (0x38, 0xBD, 0xF8) },
    Palette { bg: (0x11, 0x1C, 0x28), mid: (0x18, 0x2C, 0x3D), accent: (0x62, 0xA8, 0xDC) },
    Palette { bg: (0x14, 0x12, 0x22), mid: (0x1D, 0x1A, 0x2E), accent: (0xFF, 0x72, 0x62) },
    Palette { bg: (0x0B, 0x1A, 0x24), mid: (0x10, 0x28, 0x36), accent: (0x38, 0xBD, 0xF8) },
];

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    (
        (a.0 as f32 * (1.0 - t) + b.0 as f32 * t).clamp(0.0, 255.0) as u8,
        (a.1 as f32 * (1.0 - t) + b.1 as f32 * t).clamp(0.0, 255.0) as u8,
        (a.2 as f32 * (1.0 - t) + b.2 as f32 * t).clamp(0.0, 255.0) as u8,
    )
}

/// Build a deterministic OLED-safe gradient cover texture.
pub fn build_seed_texture(cx: &mut Cx, width: usize, height: usize, palette_idx: usize) -> Texture {
    let width = width.max(16);
    let height = height.max(16);
    let palette = &PALETTES[palette_idx % PALETTES.len()];
    let mut pixels = vec![0u32; width * height];
    let cxf = width as f32 - 1.0;
    let cyf = height as f32 - 1.0;

    for y in 0..height {
        let v = y as f32 / cyf;
        for x in 0..width {
            let u = x as f32 / cxf;
            let wave = ((u * 3.1 + v * 2.3 + palette_idx as f32 * 0.7).sin() * 0.5 + 0.5)
                * ((u * 5.0 - v * 4.0).cos() * 0.5 + 0.5);
            let base = mix(palette.bg, palette.mid, (0.10 + 0.42 * v) * (0.55 + 0.45 * wave));

            // Diagonal editorial light sweep.
            let sweep = 0.5 + 0.5 * (u * 1.6 - v * 1.2 + palette_idx as f32 * 0.35).sin();
            let c1 = mix(base, palette.accent, sweep * 0.28);

            // Soft radial highlight to simulate a focal point.
            let gx = (u - 0.66).powi(2);
            let gy = (v - 0.42).powi(2);
            let glow = (1.0 - (gx * 3.2 + gy * 4.8) * 0.34).clamp(0.0, 1.0);
            let c2 = mix(c1, palette.accent, glow * 0.30);

            // Thin horizontal luminance lines, very subtle, keep it OLED-clean.
            let line = ((v * height as f32).fract() > 0.94).then_some(1.0).unwrap_or(0.0) * 0.10;
            let c3 = mix(c2, (palette.mid.0, palette.mid.1, palette.mid.2), line);

            let r = c3.0;
            let g = c3.1;
            let b = c3.2;
            pixels[y * width + x] = (0xFFu32 << 24) | (r as u32) << 16 | (g as u32) << 8 | b as u32;
        }
    }

    Texture::new_with_format(
        cx,
        TextureFormat::VecBGRAu8_32 {
            width,
            height,
            data: Some(pixels),
            updated: TextureUpdated::Full,
        },
    )
}
