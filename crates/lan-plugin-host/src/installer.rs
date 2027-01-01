//! Plugin installation, per-id persistence and the high-level [`PluginManager`] lifecycle:
//! install both `.bpx.json` (v1 declarative) and `.bpx.js` (v2 scripted) packages, toggle,
//! update settings, inspect source for review, apply revocations and uninstall.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::PluginError;
use crate::manifest::{BpxManifest, PluginSettingField};
use crate::registry::RevocationList;
use crate::storage::atomic_write;
use crate::trust::{sha256_hex, TrustBadge};

/// Where an installed package came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Declarative `.bpx.json`.
    Json,
    /// Scripted `.bpx.js`.
    Js,
}

/// A persisted installed plugin record (stored as `meta.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledPlugin {
    /// The validated manifest.
    pub manifest: BpxManifest,
    /// Whether the plugin is enabled.
    pub enabled: bool,
    /// Trust badge at install time.
    pub trust: TrustBadge,
    /// Package source kind.
    pub source_kind: SourceKind,
    /// Install timestamp (unix seconds).
    pub installed_at: u64,
    /// Persisted setting values.
    #[serde(default)]
    pub settings_values: BTreeMap<String, serde_json::Value>,
    /// SHA-256 of the raw package source.
    pub sha256: String,
}

impl InstalledPlugin {
    /// Plugin id shortcut.
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    /// Read a persisted setting value.
    pub fn setting(&self, key: &str) -> Option<&serde_json::Value> {
        self.settings_values.get(key)
    }
}

/// One built-in sample plugin shipped for the demo / default catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SamplePlugin {
    /// Plugin id.
    pub id: String,
    /// Display name (Chinese).
    pub name: String,
    /// Primary slot id.
    pub slot: String,
    /// Raw `.bpx.json` package text.
    pub raw_json: String,
}

/// Manages installed plugins under a root directory.
#[derive(Debug, Clone)]
pub struct PluginManager {
    root: PathBuf,
}

impl PluginManager {
    /// Open (and create) the plugin root directory.
    pub fn open(root_dir: impl AsRef<Path>) -> Result<PluginManager, PluginError> {
        let root = root_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(root.join("plugins"))?;
        Ok(PluginManager { root })
    }

    /// Root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }

    fn plugin_dir(&self, id: &str) -> Result<PathBuf, PluginError> {
        Ok(self.plugins_dir().join(safe_component(id)?))
    }

    /// Install a declarative `.bpx.json` package.
    pub fn install_bpx_json(
        &mut self,
        raw_json: &str,
        trust: TrustBadge,
    ) -> Result<InstalledPlugin, PluginError> {
        let manifest = BpxManifest::from_json(raw_json)?;
        self.persist_package(&manifest, raw_json, SourceKind::Json, trust)
    }

    /// Install a scripted `.bpx.js` package (manifest supplied by the caller / runtime).
    pub fn install_bpx_js(
        &mut self,
        raw_js: &str,
        manifest: BpxManifest,
        trust: TrustBadge,
    ) -> Result<InstalledPlugin, PluginError> {
        manifest.validate()?;
        if raw_js.trim().is_empty() {
            return Err(PluginError::InvalidManifest(
                "empty .bpx.js source".to_string(),
            ));
        }
        self.persist_package(&manifest, raw_js, SourceKind::Js, trust)
    }

    fn persist_package(
        &mut self,
        manifest: &BpxManifest,
        raw_source: &str,
        source_kind: SourceKind,
        trust: TrustBadge,
    ) -> Result<InstalledPlugin, PluginError> {
        let dir = self.plugin_dir(&manifest.id)?;
        std::fs::create_dir_all(&dir)?;

        let installed = InstalledPlugin {
            manifest: manifest.clone(),
            enabled: true,
            trust,
            source_kind,
            installed_at: now_unix(),
            settings_values: default_settings(manifest),
            sha256: sha256_hex(raw_source.as_bytes()),
        };

        let meta = serde_json::to_vec_pretty(&installed)?;
        atomic_write(&dir.join("meta.json"), &meta)?;
        atomic_write(&dir.join("source.txt"), raw_source.as_bytes())?;
        Ok(installed)
    }

    /// Enable or disable an installed plugin.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), PluginError> {
        let mut installed = self.load(id)?;
        installed.enabled = enabled;
        self.write_meta(&installed)
    }

    /// Persist a single setting value for an installed plugin.
    pub fn update_plugin_setting(
        &mut self,
        id: &str,
        key: &str,
        value: serde_json::Value,
    ) -> Result<(), PluginError> {
        let mut installed = self.load(id)?;
        installed.settings_values.insert(key.to_string(), value);
        self.write_meta(&installed)
    }

    /// Return the raw package source for source review in the UI.
    pub fn inspect_source(&self, id: &str) -> Result<String, PluginError> {
        let path = self.plugin_dir(id)?.join("source.txt");
        if !path.exists() {
            return Err(PluginError::NotFound(format!("plugin source not found: {id}")));
        }
        std::fs::read_to_string(path).map_err(PluginError::from)
    }

    /// List all installed plugins, sorted by id.
    pub fn list_installed(&self) -> Result<Vec<InstalledPlugin>, PluginError> {
        let dir = self.plugins_dir();
        let mut out = Vec::new();
        if !dir.exists() {
            return Ok(out);
        }
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let meta_path = entry.path().join("meta.json");
            if !meta_path.exists() {
                continue;
            }
            let raw = std::fs::read_to_string(&meta_path)?;
            if let Ok(installed) = serde_json::from_str::<InstalledPlugin>(&raw) {
                out.push(installed);
            }
        }
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(out)
    }

    /// Uninstall a plugin (removes all of its persisted state).
    pub fn uninstall(&mut self, id: &str) -> Result<(), PluginError> {
        let dir = self.plugin_dir(id)?;
        if !dir.exists() {
            return Err(PluginError::NotFound(format!("plugin not installed: {id}")));
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    /// Auto-disable any installed plugin whose id or SHA-256 appears in the revocation list.
    /// Returns the ids that were disabled by this call.
    pub fn apply_revocations(&mut self, revoked: &RevocationList) -> Result<Vec<String>, PluginError> {
        let mut disabled = Vec::new();
        for installed in self.list_installed()? {
            if revoked.is_revoked(&installed.manifest.id, &installed.sha256) {
                let was_run_enabled = installed.enabled;
                let mut updated = installed;
                updated.enabled = false;
                updated.trust = TrustBadge::Revoked;
                self.write_meta(&updated)?;
                if was_run_enabled {
                    disabled.push(updated.manifest.id.clone());
                }
            }
        }
        Ok(disabled)
    }

    /// Install every built-in sample plugin as an unverified local package.
    pub fn install_builtin_samples(&mut self) -> Result<Vec<InstalledPlugin>, PluginError> {
        let mut installed = Vec::new();
        for sample in builtin_sample_plugins() {
            installed.push(self.install_bpx_json(&sample.raw_json, TrustBadge::LocalUnverified)?);
        }
        Ok(installed)
    }

    fn load(&self, id: &str) -> Result<InstalledPlugin, PluginError> {
        let meta_path = self.plugin_dir(id)?.join("meta.json");
        if !meta_path.exists() {
            return Err(PluginError::NotFound(format!("plugin not installed: {id}")));
        }
        let raw = std::fs::read_to_string(meta_path)?;
        serde_json::from_str::<InstalledPlugin>(&raw).map_err(PluginError::from)
    }

    fn write_meta(&self, installed: &InstalledPlugin) -> Result<(), PluginError> {
        let dir = self.plugin_dir(&installed.manifest.id)?;
        std::fs::create_dir_all(&dir)?;
        let meta = serde_json::to_vec_pretty(installed)?;
        atomic_write(&dir.join("meta.json"), &meta)
    }
}

/// Built-in sample BiliPai-compatible plugins for the demo / default catalog.
///
/// Includes SponsorBlock-style 空降规则, 弹幕净化, 动态关键词过滤 and 评论快捷模板.
pub fn builtin_sample_plugins() -> Vec<SamplePlugin> {
    let sponsor = r#"{
  "bpx_version": 1,
  "id": "official.sample.sponsor_skip",
  "name": "空降规则",
  "version": "1.0.0",
  "description": "折叠疑似广告或带货内容",
  "author": "岚官方",
  "slots": ["feed.pipe"],
  "rules": [
    { "field": "title", "op": "contains", "value": "广告", "action": "hide" },
    { "field": "tags", "op": "contains", "value": "带货", "action": "fold" }
  ]
}"#;

    let danmaku = r#"{
  "bpx_version": 1,
  "id": "official.sample.danmaku_clean",
  "name": "弹幕净化",
  "version": "1.0.0",
  "description": "屏蔽刷屏与引战弹幕",
  "author": "岚官方",
  "slots": ["feed.pipe"],
  "rules": [
    { "field": "danmaku_text", "op": "contains", "value": "关注我", "action": "hide" },
    { "field": "danmaku_text", "op": "contains", "value": "引战", "action": "hide" }
  ]
}"#;

    let dynamic = r#"{
  "bpx_version": 1,
  "id": "official.sample.dynamic_keyword",
  "name": "动态关键词过滤",
  "version": "1.0.0",
  "description": "按关键词过滤动态与推荐",
  "author": "岚官方",
  "slots": ["feed.pipe"],
  "rules": [
    { "field": "title", "op": "contains", "value": "带货", "action": "hide", "case_insensitive": true }
  ]
}"#;

    let composer = r#"{
  "bpx_version": 1,
  "id": "official.sample.comment_template",
  "name": "评论快捷模板",
  "version": "1.0.0",
  "description": "一键插入常用评论",
  "author": "岚官方",
  "slots": ["comment.composer"],
  "composer": {
    "tabs": [
      {
        "title": "快捷",
        "layout": "keyboard",
        "keys": [
          { "label": "时间", "insert": "{{time}}" },
          { "label": "前排", "insert": "前排" }
        ]
      }
    ]
  }
}"#;

    vec![
        SamplePlugin {
            id: "official.sample.sponsor_skip".to_string(),
            name: "空降规则".to_string(),
            slot: "feed.pipe".to_string(),
            raw_json: sponsor.to_string(),
        },
        SamplePlugin {
            id: "official.sample.danmaku_clean".to_string(),
            name: "弹幕净化".to_string(),
            slot: "feed.pipe".to_string(),
            raw_json: danmaku.to_string(),
        },
        SamplePlugin {
            id: "official.sample.dynamic_keyword".to_string(),
            name: "动态关键词过滤".to_string(),
            slot: "feed.pipe".to_string(),
            raw_json: dynamic.to_string(),
        },
        SamplePlugin {
            id: "official.sample.comment_template".to_string(),
            name: "评论快捷模板".to_string(),
            slot: "comment.composer".to_string(),
            raw_json: composer.to_string(),
        },
    ]
}

fn default_settings(manifest: &BpxManifest) -> BTreeMap<String, serde_json::Value> {
    let mut map = BTreeMap::new();
    for field in &manifest.settings {
        let value = match field {
            PluginSettingField::Toggle { default, .. } => serde_json::Value::Bool(*default),
            PluginSettingField::Select { default, .. } => serde_json::Value::String(default.clone()),
            PluginSettingField::Text { default, .. } => serde_json::Value::String(default.clone()),
            PluginSettingField::Slider { default, .. } => serde_json::Value::from(*default),
        };
        map.insert(field.key().to_string(), value);
    }
    map
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn safe_component(id: &str) -> Result<&str, PluginError> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") || id == "." {
        return Err(PluginError::InvalidManifest(format!(
            "unsafe plugin id for filesystem path: {id}"
        )));
    }
    Ok(id)
}
