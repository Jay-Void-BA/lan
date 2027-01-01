//! Slice 6: BiliPai BPX plugin host for project 岚 (`lan`).
//!
//! This crate is the cross-platform, pure-Rust BPX runtime. The default build has **no** JS
//! engine and **no** C dependencies, so it compiles cleanly on Linux, `aarch64-linux-android`
//! (NDK r28b) and `aarch64-ios` with zero JIT:
//!
//! - BPX v1 declarative packages (`.bpx.json`): feed / danmaku rules, `theme.skin`, `comment.composer`.
//! - BPX v2 scripted packages (`.bpx.js`): interpreted deterministically by the built-in engine,
//!   with the frozen `BiliPai` bridge (http / html / crypto / storage / log) and the 11-slot
//!   dispatcher, all isolated so a bad plugin can never take down the host.
//!
//! A real QuickJS backend (`rquickjs`) is available behind the optional `quickjs` feature without
//! affecting the default cross-compile.

pub mod bridge;
pub mod composer;
pub mod error;
pub mod installer;
mod js;
pub mod manifest;
pub mod policy;
pub mod registry;
pub mod rules;
pub mod sandbox;
pub mod skin;
pub mod slots;
pub mod storage;
pub mod trust;
pub mod value;

pub use bridge::{HostBridge, HttpResponse, HttpTransport, OfflineHttpTransport};
pub use composer::{ComposerContext, ComposerKey, ComposerSpec, ComposerTab, expand_template};
pub use error::{PluginError, PluginResult};
pub use installer::{
    builtin_sample_plugins, InstalledPlugin, PluginManager, SamplePlugin, SourceKind,
};
pub use manifest::{
    BpxManifest, PluginPermission, PluginSettingField, PluginSlot, SettingOption,
};
pub use policy::{check_permission, NetworkPolicy, SandboxBudget};
pub use registry::{PluginRegistryIndex, RegistryExtensionEntry, RegistryMaintainer, RevocationList};
pub use rules::{
    BpxRulePack, Condition, DanmakuContext, FeedItemContext, LeafCondition, MatchOp, Rule,
    RuleAction, RuleDecision, RuleField,
};
pub use sandbox::{BpxJsRuntime, SlotOutcome};
pub use skin::{resolve_skin, ResolvedSkin, SkinSpec, SkinTokens};
pub use slots::{validate_slot_output, SlotDispatcher};
pub use storage::PluginStorage;
pub use trust::{
    hmac_sha256_base64, sha256_hex, verify_sha256_hex, HmacSha256Verifier, KeyPinStore, PinnedKey,
    SignatureVerifier, TrustBadge,
};
pub use value::Value;

/// Thin high-level facade over [`PluginManager`] for the Plugin Center UI.
#[derive(Debug, Clone)]
pub struct PluginHost {
    manager: PluginManager,
}

impl PluginHost {
    /// Open the plugin host rooted at `root_dir`.
    pub fn open(root_dir: impl AsRef<std::path::Path>) -> PluginResult<PluginHost> {
        Ok(PluginHost {
            manager: PluginManager::open(root_dir)?,
        })
    }

    /// Install a `.bpx.json` package.
    pub fn install_bpx_json(
        &mut self,
        raw_json: &str,
        trust: TrustBadge,
    ) -> PluginResult<InstalledPlugin> {
        self.manager.install_bpx_json(raw_json, trust)
    }

    /// Install a `.bpx.js` package.
    pub fn install_bpx_js(
        &mut self,
        raw_js: &str,
        manifest: BpxManifest,
        trust: TrustBadge,
    ) -> PluginResult<InstalledPlugin> {
        self.manager.install_bpx_js(raw_js, manifest, trust)
    }

    /// List installed plugins.
    pub fn list_installed(&self) -> PluginResult<Vec<InstalledPlugin>> {
        self.manager.list_installed()
    }

    /// Enable / disable a plugin.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> PluginResult<()> {
        self.manager.set_enabled(id, enabled)
    }

    /// Uninstall a plugin.
    pub fn uninstall(&mut self, id: &str) -> PluginResult<()> {
        self.manager.uninstall(id)
    }

    /// Access the underlying manager.
    pub fn manager(&self) -> &PluginManager {
        &self.manager
    }

    /// Mutable access to the underlying manager.
    pub fn manager_mut(&mut self) -> &mut PluginManager {
        &mut self.manager
    }
}
