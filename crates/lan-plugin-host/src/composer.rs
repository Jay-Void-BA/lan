//! Phase 6a: `comment.composer` templates and quick-insert snippets.
//!
//! Pure-Rust placeholder expansion with no regex. Supports the BiliPai composer shortcut
//! tokens: `{{time}}`, `{{date}}`, `{{selection}}`, `{{up_name}}`, `{{bvid}}` and `{{cursor}}`.

use serde::{Deserialize, Serialize};

use crate::error::PluginError;

/// Runtime values used to expand composer templates.
#[derive(Debug, Clone, Default)]
pub struct ComposerContext {
    /// Current time, e.g. `20:15`.
    pub time: String,
    /// Current date, e.g. `2026-12-27`.
    pub date: String,
    /// Current text selection.
    pub selection: String,
    /// UP name of the video being commented on.
    pub up_name: Option<String>,
    /// BVID of the video being commented on.
    pub bvid: Option<String>,
}

/// One quick-insert key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposerKey {
    /// Button label (Chinese).
    pub label: String,
    /// Text inserted when tapped (may contain placeholders).
    #[serde(default)]
    pub insert: String,
    /// Optional variants cycled on long-press.
    #[serde(default)]
    pub variants: Vec<String>,
}

/// A composer tab (keyboard layout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposerTab {
    /// Optional stable id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Tab title (Chinese).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Layout hint (e.g. `keyboard`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// Keys in this tab.
    #[serde(default)]
    pub keys: Vec<ComposerKey>,
}

/// A parsed `comment.composer` specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposerSpec {
    /// Tabs.
    #[serde(default)]
    pub tabs: Vec<ComposerTab>,
}

impl ComposerSpec {
    /// Parse a composer spec from JSON text.
    pub fn from_json(raw: &str) -> Result<ComposerSpec, PluginError> {
        let value: serde_json::Value = serde_json::from_str(raw)?;
        let spec_value = value.get("composer").cloned().unwrap_or(value);
        let spec: ComposerSpec = serde_json::from_value(spec_value)?;
        Ok(spec)
    }

    /// Expand every quick-insert snippet into `(label, expanded_text)` pairs.
    pub fn quick_inserts(&self, ctx: &ComposerContext) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for tab in &self.tabs {
            for key in &tab.keys {
                out.push((key.label.clone(), expand_template(&key.insert, ctx)));
            }
        }
        out
    }

    /// Expand a specific key's main text and variants, matching by label.
    pub fn expand_key(&self, label: &str, ctx: &ComposerContext) -> Option<Vec<String>> {
        for tab in &self.tabs {
            for key in &tab.keys {
                if key.label == label {
                    let mut expanded = Vec::with_capacity(key.variants.len() + 1);
                    expanded.push(expand_template(&key.insert, ctx));
                    for variant in &key.variants {
                        expanded.push(expand_template(variant, ctx));
                    }
                    return Some(expanded);
                }
            }
        }
        None
    }
}

/// Expand `{{token}}` placeholders in `template` against `ctx`. Unknown tokens are preserved.
pub fn expand_template(template: &str, ctx: &ComposerContext) -> String {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let found = if bytes[i] == b'{' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            find_double_brace_close(bytes, i + 2).and_then(|close| {
                resolve_token(&template[i + 2..close], ctx).map(|replacement| (replacement, close))
            })
        } else {
            None
        };
        if let Some((replacement, close)) = found {
            out.push_str(&replacement);
            i = close + 2;
            continue;
        }
        // Push one UTF-8 character.
        let ch_len = utf8_len(bytes[i]);
        let end = (i + ch_len).min(bytes.len());
        out.push_str(&template[i..end]);
        i = end;
    }
    out
}

fn find_double_brace_close(bytes: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < bytes.len() {
        if bytes[i] == b'}' && bytes[i + 1] == b'}' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn resolve_token(token: &str, ctx: &ComposerContext) -> Option<String> {
    match token.trim() {
        "time" => Some(ctx.time.clone()),
        "date" => Some(ctx.date.clone()),
        "selection" => Some(ctx.selection.clone()),
        "up_name" => Some(ctx.up_name.clone().unwrap_or_default()),
        "bvid" => Some(ctx.bvid.clone().unwrap_or_default()),
        "cursor" => Some(String::new()),
        _ => None,
    }
}

fn utf8_len(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte >> 5 == 0b110 {
        2
    } else if byte >> 4 == 0b1110 {
        3
    } else if byte >> 3 == 0b1111_0 {
        4
    } else {
        1
    }
}
