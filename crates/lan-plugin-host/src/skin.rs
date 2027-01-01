//! Phase 6a: OLED-safe `theme.skin` resolver.
//!
//! Lan is dark-only with a pure `#000000` canvas. This resolver maps the BiliPai dark tokens
//! (and `seekbarAccent`) onto Lan tokens, **always** keeps the canvas at pure `#000000` even if
//! a plugin requests a white / grey background, and lifts any accent / text colour until it
//! clears WCAG AA contrast (>= 4.5:1) against the black canvas. Light and liquid-glass tokens
//! are recorded but ignored.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::PluginError;

/// The lantern pure-black OLED canvas. Never overwritten.
pub const OLED_CANVAS: &str = "#000000";
const DEFAULT_ACCENT: &str = "#1BA1E2";
const DEFAULT_TEXT_PRIMARY: &str = "#FFFFFF";
const DEFAULT_TEXT_SECONDARY: &str = "#B0B0B0";
const AA_CONTRAST: f64 = 4.5;

/// Token buckets from a BPX `theme.skin` package.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinTokens {
    /// Light tokens (ignored by Lan).
    #[serde(default)]
    pub light: BTreeMap<String, String>,
    /// Dark tokens (mapped onto Lan tokens).
    #[serde(default)]
    pub dark: BTreeMap<String, String>,
    /// Liquid-glass tokens (ignored by Lan).
    #[serde(default, rename = "liquidGlass")]
    pub liquid_glass: BTreeMap<String, String>,
}

/// A parsed `theme.skin` specification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinSpec {
    /// Surfaces the skin wants to restyle (informational).
    #[serde(default)]
    pub surfaces: Vec<String>,
    /// Colour token buckets.
    #[serde(default)]
    pub tokens: SkinTokens,
}

impl SkinSpec {
    /// Parse a `.bpx.json` skin package, accepting either a bare skin object or one nested under
    /// a `skin` key.
    pub fn from_json(raw: &str) -> Result<SkinSpec, PluginError> {
        let value: serde_json::Value = serde_json::from_str(raw)?;
        let skin = value.get("skin").cloned().unwrap_or(value);
        let spec: SkinSpec = serde_json::from_value(skin)?;
        Ok(spec)
    }
}

/// The resolved Lan token set. `canvas` is always [`OLED_CANVAS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSkin {
    /// Always `#000000`.
    pub canvas: String,
    /// Primary accent (contrast-corrected).
    pub accent: String,
    /// Seekbar accent (contrast-corrected).
    pub seekbar_accent: String,
    /// Primary text (contrast-corrected).
    pub text_primary: String,
    /// Secondary text (contrast-corrected).
    pub text_secondary: String,
    /// Whether a plugin-supplied background was ignored.
    pub background_ignored: bool,
    /// Human-readable (Chinese) notes for the diagnostics UI.
    pub warnings: Vec<String>,
}

impl ResolvedSkin {
    /// Contrast ratio of the accent against the canvas.
    pub fn accent_contrast(&self) -> f64 {
        contrast_ratio_hex(&self.accent, &self.canvas).unwrap_or(0.0)
    }

    /// Whether every text/accent token clears WCAG AA against the canvas.
    pub fn meets_wcag_aa(&self) -> bool {
        let pairs = [
            (&self.accent, &self.canvas),
            (&self.seekbar_accent, &self.canvas),
            (&self.text_primary, &self.canvas),
            (&self.text_secondary, &self.canvas),
        ];
        pairs
            .iter()
            .all(|(fg, bg)| contrast_ratio_hex(fg.as_str(), bg.as_str()).map_or(false, |ratio| ratio >= AA_CONTRAST))
    }
}

/// Resolve a `theme.skin` spec into Lan's dark-only token set.
pub fn resolve_skin(spec: &SkinSpec) -> ResolvedSkin {
    let mut warnings = Vec::new();
    let mut background_ignored = false;

    // Reject any attempt to alter the canvas.
    for key in ["background", "canvas", "bg", "surface", "base"] {
        if let Some(value) = spec.tokens.dark.get(key) {
            let differs = !value.eq_ignore_ascii_case(OLED_CANVAS);
            if differs {
                background_ignored = true;
                warnings.push(format!("已忽略插件背景色 {value}，保持纯黑画布"));
            }
        }
    }
    if !spec.tokens.light.is_empty() {
        warnings.push("已忽略浅色主题令牌".to_string());
    }
    if !spec.tokens.liquid_glass.is_empty() {
        warnings.push("已忽略液态玻璃令牌".to_string());
    }

    let accent_raw = spec
        .tokens
        .dark
        .get("accent")
        .or_else(|| spec.tokens.dark.get("seekbarAccent"))
        .map(String::as_str)
        .unwrap_or(DEFAULT_ACCENT);
    let seekbar_raw = spec
        .tokens
        .dark
        .get("seekbarAccent")
        .map(String::as_str)
        .unwrap_or(accent_raw);
    let text_primary_raw = spec
        .tokens
        .dark
        .get("textPrimary")
        .map(String::as_str)
        .unwrap_or(DEFAULT_TEXT_PRIMARY);
    let text_secondary_raw = spec
        .tokens
        .dark
        .get("textSecondary")
        .map(String::as_str)
        .unwrap_or(DEFAULT_TEXT_SECONDARY);

    ResolvedSkin {
        canvas: OLED_CANVAS.to_string(),
        accent: ensure_aa(accent_raw, DEFAULT_ACCENT),
        seekbar_accent: ensure_aa(seekbar_raw, DEFAULT_ACCENT),
        text_primary: ensure_aa(text_primary_raw, DEFAULT_TEXT_PRIMARY),
        text_secondary: ensure_aa(text_secondary_raw, DEFAULT_TEXT_SECONDARY),
        background_ignored,
        warnings,
    }
}

/// Force a colour to clear WCAG AA against the black canvas, falling back to `fallback` if the
/// input is not a valid hex colour.
fn ensure_aa(color: &str, fallback: &str) -> String {
    let rgb = parse_hex_color(color)
        .or_else(|| parse_hex_color(fallback))
        .unwrap_or((255, 255, 255));
    let lifted = lighten_to_contrast(rgb, (0, 0, 0), AA_CONTRAST);
    format_hex(lifted)
}

/// Lighten `rgb` toward white until it clears `target` contrast against `bg`.
pub fn lighten_to_contrast(rgb: (u8, u8, u8), bg: (u8, u8, u8), target: f64) -> (u8, u8, u8) {
    let mut current = rgb;
    for _ in 0..100 {
        if contrast_ratio_rgb(current, bg) >= target {
            return current;
        }
        current = (
            lighten_channel(current.0),
            lighten_channel(current.1),
            lighten_channel(current.2),
        );
    }
    current
}

fn lighten_channel(channel: u8) -> u8 {
    let value = channel as f64;
    (value + (255.0 - value) * 0.1).round().clamp(0.0, 255.0) as u8
}

/// WCAG relative luminance of an sRGB colour in `0.0..=1.0`.
pub fn relative_luminance_rgb(rgb: (u8, u8, u8)) -> f64 {
    let r = linearize(rgb.0);
    let g = linearize(rgb.1);
    let b = linearize(rgb.2);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn linearize(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG contrast ratio between two sRGB colours.
pub fn contrast_ratio_rgb(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance_rgb(a);
    let lb = relative_luminance_rgb(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Parse `#rgb` or `#rrggbb` (with or without the leading `#`).
pub fn parse_hex_color(raw: &str) -> Option<(u8, u8, u8)> {
    let raw = raw.trim().trim_start_matches('#');
    match raw.len() {
        3 => {
            let r = u8::from_str_radix(&raw[0..1], 16).ok()?;
            let g = u8::from_str_radix(&raw[1..2], 16).ok()?;
            let b = u8::from_str_radix(&raw[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17))
        }
        6 => {
            let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
            let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
            let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn format_hex(rgb: (u8, u8, u8)) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2)
}

/// Contrast ratio between two hex colours, or `None` if either is unparseable.
pub fn contrast_ratio_hex(a: &str, b: &str) -> Option<f64> {
    let ca = parse_hex_color(a)?;
    let cb = parse_hex_color(b)?;
    Some(contrast_ratio_rgb(ca, cb))
}
