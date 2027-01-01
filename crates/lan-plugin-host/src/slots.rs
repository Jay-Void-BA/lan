//! Phase 6b: the 11-slot dispatcher with graceful failure isolation.
//!
//! A failing or runaway plugin is contained here: [`SlotDispatcher::dispatch`] wraps handler
//! execution in `catch_unwind` and converts budget trips / script errors / panics into
//! [`SlotOutcome::Failed`] so the host application never crashes.

use crate::bridge::HostBridge;
use crate::error::PluginError;
use crate::manifest::PluginSlot;
use crate::sandbox::{BpxJsRuntime, SlotOutcome};

/// Maximum number of feed items a data provider slot may return.
const MAX_FEED_ITEMS: usize = 100;

/// Dispatches slot invocations to a plugin runtime with isolation and output validation.
pub struct SlotDispatcher;

impl SlotDispatcher {
    /// Dispatch one slot. Never panics; failures are returned as [`SlotOutcome::Failed`].
    pub fn dispatch(
        runtime: &BpxJsRuntime,
        slot: PluginSlot,
        bridge: &mut HostBridge,
        input: &serde_json::Value,
    ) -> SlotOutcome {
        if runtime.handler_name_for_slot(slot).is_none() {
            return SlotOutcome::Skipped;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            runtime.call_handler_for_slot(slot, bridge, input)
        }));
        match result {
            Ok(Ok(value)) => match validate_slot_output(slot, &value) {
                Ok(()) => SlotOutcome::Handled(value),
                Err(error) => SlotOutcome::Failed(error),
            },
            Ok(Err(error)) => SlotOutcome::Failed(error),
            Err(_) => SlotOutcome::Failed(PluginError::ScriptError(format!(
                "plugin '{}' panicked while handling slot '{}'; isolated",
                runtime.manifest().id,
                slot.id()
            ))),
        }
    }

    /// Dispatch every slot the plugin declares.
    pub fn dispatch_all(
        runtime: &BpxJsRuntime,
        bridge: &mut HostBridge,
        input: &serde_json::Value,
    ) -> Vec<(PluginSlot, SlotOutcome)> {
        let slots = runtime.manifest().slots.clone();
        let mut results = Vec::with_capacity(slots.len());
        for slot in slots {
            let outcome = Self::dispatch(runtime, slot, bridge, input);
            results.push((slot, outcome));
        }
        results
    }
}

/// Validate a plugin's structured output for a given slot. Returns a `ScriptError` when the
/// output violates the host contract.
pub fn validate_slot_output(
    slot: PluginSlot,
    value: &serde_json::Value,
) -> Result<(), PluginError> {
    match slot {
        PluginSlot::ChannelFeed | PluginSlot::SearchSource => {
            let count = value.as_array().map_or(0, |items| items.len());
            if count > MAX_FEED_ITEMS {
                return Err(PluginError::ScriptError(format!(
                    "slot '{}' returned {} items (limit {})",
                    slot.id(),
                    count,
                    MAX_FEED_ITEMS
                )));
            }
        }
        PluginSlot::PlayerControl => {
            let rate = value.get("rate").and_then(serde_json::Value::as_f64);
            let out_of_range = matches!(rate, Some(value) if !(0.25..=3.0).contains(&value));
            if out_of_range {
                let actual = rate.unwrap_or(0.0);
                return Err(PluginError::ScriptError(format!(
                    "player rate {actual} is outside [0.25, 3.0]"
                )));
            }
        }
        _ => {}
    }
    Ok(())
}
