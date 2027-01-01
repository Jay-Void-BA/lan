//! BPX manifest schema (BPX v1 and v2), the 11 BiliPai slots, the declarative settings DSL
//! and the strict validator that gates installation.
//!
//! The slot identifiers below are the *exact* eleven slot ids documented in
//! `2026-12-27-slice6-bilipai-login-and-plugins-research.md` (section 2.2.3):
//! `detail.companion`, `action.menu`, `player.track`, `player.control`, `home.lens`,
//! `channel.feed`, `search.source`, `community.craft`, `comment.composer`, `feed.pipe`,
//! `theme.skin`.

use serde::{Deserialize, Serialize};

use crate::error::PluginError;

/// The eleven BiliPai BPX mount slots. Serialized with their exact dotted ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginSlot {
    /// `detail.companion` - companion sheet on the video detail page.
    #[serde(rename = "detail.companion")]
    DetailCompanion,
    /// `action.menu` - extra entries in the action menu.
    #[serde(rename = "action.menu")]
    ActionMenu,
    /// `player.track` - danmaku / subtitle / marker tracks.
    #[serde(rename = "player.track")]
    PlayerTrack,
    /// `player.control` - player control events.
    #[serde(rename = "player.control")]
    PlayerControl,
    /// `home.lens` - recommendation re-ranking.
    #[serde(rename = "home.lens")]
    HomeLens,
    /// `channel.feed` - channel feed provider.
    #[serde(rename = "channel.feed")]
    ChannelFeed,
    /// `search.source` - aggregated search provider.
    #[serde(rename = "search.source")]
    SearchSource,
    /// `community.craft` - comment enhancement.
    #[serde(rename = "community.craft")]
    CommunityCraft,
    /// `comment.composer` - comment keyboard / templates.
    #[serde(rename = "comment.composer")]
    CommentComposer,
    /// `feed.pipe` - declarative feed / danmaku rule pipeline.
    #[serde(rename = "feed.pipe")]
    FeedPipe,
    /// `theme.skin` - theme token overrides.
    #[serde(rename = "theme.skin")]
    ThemeSkin,
}

impl PluginSlot {
    /// The exact dotted slot id.
    pub fn id(self) -> &'static str {
        match self {
            PluginSlot::DetailCompanion => "detail.companion",
            PluginSlot::ActionMenu => "action.menu",
            PluginSlot::PlayerTrack => "player.track",
            PluginSlot::PlayerControl => "player.control",
            PluginSlot::HomeLens => "home.lens",
            PluginSlot::ChannelFeed => "channel.feed",
            PluginSlot::SearchSource => "search.source",
            PluginSlot::CommunityCraft => "community.craft",
            PluginSlot::CommentComposer => "comment.composer",
            PluginSlot::FeedPipe => "feed.pipe",
            PluginSlot::ThemeSkin => "theme.skin",
        }
    }

    /// The JS handler name a BPX v2 package exposes for this slot (from `bpx-env.d.ts`).
    pub fn handler_name(self) -> &'static str {
        match self {
            PluginSlot::DetailCompanion => "onOpenSheet",
            PluginSlot::ActionMenu => "onAction",
            PluginSlot::PlayerTrack => "loadTracks",
            PluginSlot::PlayerControl => "onPlayerEvent",
            PluginSlot::HomeLens => "rerankCandidates",
            PluginSlot::ChannelFeed => "loadChannelFeed",
            PluginSlot::SearchSource => "search",
            PluginSlot::CommunityCraft => "enhanceComments",
            PluginSlot::CommentComposer => "onComposerAction",
            PluginSlot::FeedPipe => "filterFeed",
            PluginSlot::ThemeSkin => "resolveSkin",
        }
    }

    /// All eleven slots, in declaration order.
    pub fn all() -> [PluginSlot; 11] {
        [
            PluginSlot::DetailCompanion,
            PluginSlot::ActionMenu,
            PluginSlot::PlayerTrack,
            PluginSlot::PlayerControl,
            PluginSlot::HomeLens,
            PluginSlot::ChannelFeed,
            PluginSlot::SearchSource,
            PluginSlot::CommunityCraft,
            PluginSlot::CommentComposer,
            PluginSlot::FeedPipe,
            PluginSlot::ThemeSkin,
        ]
    }
}

/// A capability a plugin must declare before the host will honour it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginPermission {
    /// Outbound HTTP via the bridge.
    Network,
    /// Account-isolated key-value storage.
    Storage,
    /// Clipboard writes.
    ClipboardWrite,
    /// Opening external links.
    OpenExternalLink,
    /// Player control (rate / seek / pause).
    PlayerControl,
    /// Reading the current comment draft.
    DraftRead,
    /// Reading video metadata for the host context.
    VideoContext,
    /// Launching external media playback.
    ExternalPlayback,
    /// Receiving lifecycle events.
    Events,
}

impl PluginPermission {
    /// Stable identifier used in diagnostics and permission-denied messages.
    pub fn id(self) -> &'static str {
        match self {
            PluginPermission::Network => "network",
            PluginPermission::Storage => "storage",
            PluginPermission::ClipboardWrite => "clipboardWrite",
            PluginPermission::OpenExternalLink => "openExternalLink",
            PluginPermission::PlayerControl => "playerControl",
            PluginPermission::DraftRead => "draftRead",
            PluginPermission::VideoContext => "videoContext",
            PluginPermission::ExternalPlayback => "externalPlayback",
            PluginPermission::Events => "events",
        }
    }
}

/// One option of a `select` setting field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingOption {
    /// Machine value persisted in settings.
    pub value: String,
    /// Chinese label rendered by the native settings UI.
    pub label: String,
}

/// Declarative settings DSL field. Tagged with a `type` discriminator so the native UI can
/// render each control without executing any plugin code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PluginSettingField {
    /// Boolean switch.
    Toggle {
        /// Persistence key.
        key: String,
        /// Chinese label.
        label: String,
        /// Default value.
        default: bool,
        /// Optional Chinese description.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// Single-choice dropdown.
    Select {
        /// Persistence key.
        key: String,
        /// Chinese label.
        label: String,
        /// Choices.
        options: Vec<SettingOption>,
        /// Default choice value.
        default: String,
    },
    /// Free text input.
    Text {
        /// Persistence key.
        key: String,
        /// Chinese label.
        label: String,
        /// Default text.
        #[serde(default)]
        default: String,
        /// Placeholder hint.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
    },
    /// Continuous slider.
    Slider {
        /// Persistence key.
        key: String,
        /// Chinese label.
        label: String,
        /// Minimum.
        min: f64,
        /// Maximum.
        max: f64,
        /// Step size.
        step: f64,
        /// Default value.
        default: f64,
    },
}

impl PluginSettingField {
    /// The persistence key for this field.
    pub fn key(&self) -> &str {
        match self {
            PluginSettingField::Toggle { key, .. }
            | PluginSettingField::Select { key, .. }
            | PluginSettingField::Text { key, .. }
            | PluginSettingField::Slider { key, .. } => key,
        }
    }

    /// The Chinese label for this field.
    pub fn label(&self) -> &str {
        match self {
            PluginSettingField::Toggle { label, .. }
            | PluginSettingField::Select { label, .. }
            | PluginSettingField::Text { label, .. }
            | PluginSettingField::Slider { label, .. } => label,
        }
    }
}

/// Full BPX v1 / v2 manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BpxManifest {
    /// Reverse-DNS or slug plugin id (e.g. `community.author.my_ext`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// SemVer-ish version string.
    pub version: String,
    /// BPX protocol version (`1` or `2`).
    #[serde(default = "default_bpx_version")]
    pub bpx_version: u32,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Author display string.
    #[serde(default)]
    pub author: String,
    /// Minimum host version (informational; host gates independently).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_host_version: Option<String>,
    /// Declared mount slots.
    #[serde(default)]
    pub slots: Vec<PluginSlot>,
    /// Declared capabilities.
    #[serde(default)]
    pub permissions: Vec<PluginPermission>,
    /// Declarative settings schema.
    #[serde(default)]
    pub settings: Vec<PluginSettingField>,
    /// Optional relative entry point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
}

fn default_bpx_version() -> u32 {
    2
}

impl BpxManifest {
    /// Parse and validate a manifest from JSON text.
    pub fn from_json(raw: &str) -> Result<BpxManifest, PluginError> {
        let manifest: BpxManifest = serde_json::from_str(raw)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Strict structural validation. Returns the first failure encountered.
    pub fn validate(&self) -> Result<(), PluginError> {
        validate_plugin_id(&self.id)?;
        if self.name.trim().is_empty() {
            return Err(PluginError::InvalidManifest(
                "name must not be empty".to_string(),
            ));
        }
        validate_version(&self.version)?;
        if self.bpx_version < 1 || self.bpx_version > 2 {
            return Err(PluginError::UnsupportedBpxVersion(self.bpx_version));
        }
        if let Some(entry) = &self.entry {
            validate_entry_path(entry)?;
        }
        for field in &self.settings {
            if field.key().trim().is_empty() {
                return Err(PluginError::InvalidManifest(
                    "setting key must not be empty".to_string(),
                ));
            }
        }
        Ok(())
    }

    /// Whether the plugin declares a given capability.
    pub fn has_permission(&self, permission: PluginPermission) -> bool {
        self.permissions.contains(&permission)
    }

    /// Whether the plugin mounts a given slot.
    pub fn mounts(&self, slot: PluginSlot) -> bool {
        self.slots.contains(&slot)
    }
}

/// Validate a reverse-DNS / slug plugin id.
///
/// Accepts lowercase ASCII letters, digits, `.`, `_` and `-`; rejects empty ids, uppercase,
/// whitespace, punctuation, leading / trailing separators and `..` traversal sequences.
pub fn validate_plugin_id(id: &str) -> Result<(), PluginError> {
    if id.is_empty() {
        return Err(PluginError::InvalidManifest("id must not be empty".to_string()));
    }
    if id.len() > 200 {
        return Err(PluginError::InvalidManifest(
            "id is longer than 200 bytes".to_string(),
        ));
    }
    if id.contains("..") {
        return Err(PluginError::InvalidManifest(format!(
            "id must not contain '..': {id}"
        )));
    }
    let mut chars = id.chars();
    if let Some(first) = chars.next() {
        let bad_start = !is_id_char(first) || matches!(first, '.' | '_' | '-');
        if bad_start {
            return Err(PluginError::InvalidManifest(format!(
                "id must start with a letter or digit: {id}"
            )));
        }
    }
    if let Some(last) = id.chars().last() {
        let bad_end = matches!(last, '.' | '_' | '-');
        if bad_end {
            return Err(PluginError::InvalidManifest(format!(
                "id must end with a letter or digit: {id}"
            )));
        }
    }
    for ch in id.chars() {
        if !is_id_char(ch) {
            return Err(PluginError::InvalidManifest(format!(
                "id contains an illegal character {ch:?}: {id}"
            )));
        }
    }
    Ok(())
}

fn is_id_char(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-')
}

/// Validate a SemVer-ish version string (2 or 3 numeric dot components, optional pre-release
/// and build metadata).
pub fn validate_version(version: &str) -> Result<(), PluginError> {
    if version.trim().is_empty() {
        return Err(PluginError::InvalidManifest(
            "version must not be empty".to_string(),
        ));
    }
    let without_build = version.split('+').next().unwrap_or(version);
    let core = without_build.split('-').next().unwrap_or(without_build);
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return Err(PluginError::InvalidManifest(format!(
            "version must have 2 or 3 numeric components: {version}"
        )));
    }
    for part in parts {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return Err(PluginError::InvalidManifest(format!(
                "version component is not numeric: {version}"
            )));
        }
    }
    Ok(())
}

/// Guard an `entry` path against traversal and absolute escapes.
pub fn validate_entry_path(entry: &str) -> Result<(), PluginError> {
    if entry.trim().is_empty() {
        return Err(PluginError::InvalidManifest(
            "entry must not be empty when present".to_string(),
        ));
    }
    if entry.contains('\0') {
        return Err(PluginError::InvalidManifest(
            "entry must not contain NUL".to_string(),
        ));
    }
    if entry.starts_with('/') || entry.starts_with('\\') {
        return Err(PluginError::InvalidManifest(format!(
            "entry must be a relative path: {entry}"
        )));
    }
    if entry.contains('\\') {
        return Err(PluginError::InvalidManifest(format!(
            "entry must use forward slashes only: {entry}"
        )));
    }
    // Reject Windows drive prefixes such as `C:`.
    let bytes = entry.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return Err(PluginError::InvalidManifest(format!(
            "entry must not be an absolute drive path: {entry}"
        )));
    }
    for component in entry.split('/') {
        if component == ".." {
            return Err(PluginError::InvalidManifest(format!(
                "entry must not contain path traversal: {entry}"
            )));
        }
    }
    Ok(())
}
