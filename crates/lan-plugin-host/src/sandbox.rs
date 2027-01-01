//! Phase 6b: the BPX v2 `.bpx.js` sandbox runtime.
//!
//! [`BpxJsRuntime`] parses a `.bpx.js` descriptor (`globalThis.BPX = { manifest, handlers }`),
//! extracts the embedded manifest, compiles the handler hooks and executes them with the
//! per-invocation [`SandboxBudget`]. The default build runs a deterministic pure-Rust interpreter
//! (`crate::js`); a real `rquickjs` backend can be slotted in behind the `quickjs` feature.

use std::collections::BTreeMap;

use crate::bridge::HostBridge;
use crate::error::PluginError;
use crate::js;
use crate::manifest::{BpxManifest, PluginSlot};
use crate::policy::SandboxBudget;
use crate::value::Value;

/// The outcome of dispatching one slot to a plugin.
#[derive(Debug)]
pub enum SlotOutcome {
    /// The plugin handled the slot and returned validated output.
    Handled(serde_json::Value),
    /// The plugin does not handle this slot.
    Skipped,
    /// The plugin failed; the host isolated the failure and remains healthy.
    Failed(PluginError),
}

impl SlotOutcome {
    /// Whether the plugin produced output.
    pub fn is_handled(&self) -> bool {
        matches!(self, SlotOutcome::Handled(_))
    }

    /// The isolated error, if any.
    pub fn error(&self) -> Option<&PluginError> {
        match self {
            SlotOutcome::Failed(error) => Some(error),
            _ => None,
        }
    }
}

/// A loaded BPX v2 runtime bound to one plugin.
pub struct BpxJsRuntime {
    manifest: BpxManifest,
    handlers: BTreeMap<String, js::Function>,
    budget: SandboxBudget,
}

impl BpxJsRuntime {
    /// Parse a `.bpx.js` descriptor into a runtime.
    pub fn from_source(raw_js: &str, budget: SandboxBudget) -> Result<BpxJsRuntime, PluginError> {
        let manifest_json = js::extract_manifest_json(raw_js)?;
        let manifest: BpxManifest = serde_json::from_str(&manifest_json)?;
        manifest.validate()?;
        let handlers = js::parse_handlers(raw_js)?;
        Ok(BpxJsRuntime {
            manifest,
            handlers,
            budget,
        })
    }

    /// The embedded manifest.
    pub fn manifest(&self) -> &BpxManifest {
        &self.manifest
    }

    /// The active sandbox budget.
    pub fn budget(&self) -> &SandboxBudget {
        &self.budget
    }

    /// All declared handler names.
    pub fn handler_names(&self) -> impl Iterator<Item = &str> + '_ {
        self.handlers.keys().map(String::as_str)
    }

    /// Whether a named handler exists.
    pub fn has_handler(&self, name: &str) -> bool {
        self.handlers.contains_key(name)
    }

    /// Resolve the handler name a slot should call, if the plugin has one.
    pub fn handler_name_for_slot(&self, slot: PluginSlot) -> Option<String> {
        let primary = slot.handler_name();
        if self.handlers.contains_key(primary) {
            Some(primary.to_string())
        } else if self.handlers.contains_key(slot.id()) {
            Some(slot.id().to_string())
        } else {
            None
        }
    }

    /// Call a named handler directly, enforcing the sandbox budget.
    pub fn call_handler(
        &self,
        name: &str,
        bridge: &mut HostBridge,
        input: &serde_json::Value,
    ) -> Result<serde_json::Value, PluginError> {
        let function = self
            .handlers
            .get(name)
            .ok_or_else(|| PluginError::NotFound(format!("handler '{name}' not found")))?;
        bridge.begin_invocation();
        let value = js::execute(function, bridge, &self.budget, Value::from_json(input))?;
        Ok(value.to_json())
    }

    /// Call the handler bound to `slot` (or error if the plugin does not handle it).
    pub fn call_handler_for_slot(
        &self,
        slot: PluginSlot,
        bridge: &mut HostBridge,
        input: &serde_json::Value,
    ) -> Result<serde_json::Value, PluginError> {
        let name = self.handler_name_for_slot(slot).ok_or_else(|| {
            PluginError::NotFound(format!("plugin '{}' has no handler for slot {}", self.manifest.id, slot.id()))
        })?;
        self.call_handler(&name, bridge, input)
    }
}

/// Optional QuickJS backend hook. Enabling the `quickjs` feature marks the seam where a real
/// `rquickjs` runtime (QuickJS is a pure interpreter, so it is iOS-safe and JIT-free) can replace
/// the pure-Rust interpreter. The default build never pulls a C toolchain.
#[cfg(feature = "quickjs")]
pub mod quickjs_hook {
    use crate::error::PluginError;

    /// Explanation returned if the feature is enabled before the backend is wired in.
    pub fn backend_status() -> PluginError {
        PluginError::ScriptError(
            "quickjs feature enabled: wire the rquickjs backend into BpxJsRuntime here".to_string(),
        )
    }
}
