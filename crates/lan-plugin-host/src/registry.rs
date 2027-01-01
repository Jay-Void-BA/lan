//! Registry index (`registry.json`) and revocation list (`revoked.json`) parsers plus the
//! integrity helpers that let the installer reject tampered or revoked packages.

use serde::{Deserialize, Serialize};

use crate::error::PluginError;
use crate::trust::{sha256_hex, verify_sha256_hex, TrustBadge};

/// Maintainer metadata for a registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryMaintainer {
    /// Display name.
    pub name: String,
    /// Bilibili mid, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bili_mid: Option<u64>,
    /// Maintainer URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// One plugin entry in a registry index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryExtensionEntry {
    /// Plugin id (reverse-DNS / slug).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Minimum host app version code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app_version_code: Option<u64>,
    /// Declared slots.
    #[serde(default)]
    pub slots: Vec<String>,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Package download URL.
    pub download_url: String,
    /// Expected lowercase hex SHA-256 of the package.
    pub sha256: String,
    /// Optional Base64 signature over the package hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Author display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_name: Option<String>,
    /// Author Bilibili mid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_bili_mid: Option<u64>,
    /// Changelog text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
}

/// Parsed `registry.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryIndex {
    /// Registry schema version (defaults to 1).
    #[serde(default = "default_registry_version")]
    pub registry_version: u32,
    /// Registry display name.
    #[serde(default)]
    pub name: String,
    /// Maintainer metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maintainer: Option<RegistryMaintainer>,
    /// ISO timestamp of last update.
    #[serde(default)]
    pub updated_at: String,
    /// Pinned public key PEM for signature verification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key_pem: Option<String>,
    /// Ids revoked by this registry.
    #[serde(default)]
    pub revoked_ids: Vec<String>,
    /// Plugin entries.
    #[serde(default)]
    pub extensions: Vec<RegistryExtensionEntry>,
}

fn default_registry_version() -> u32 {
    1
}

impl PluginRegistryIndex {
    /// Parse a `registry.json` document.
    pub fn parse(raw: &str) -> Result<PluginRegistryIndex, PluginError> {
        let index: PluginRegistryIndex = serde_json::from_str(raw)?;
        Ok(index)
    }

    /// Find an entry by id.
    pub fn find(&self, id: &str) -> Option<&RegistryExtensionEntry> {
        self.extensions.iter().find(|entry| entry.id == id)
    }

    /// Verify that `package` bytes match the entry's declared SHA-256.
    pub fn verify_entry_sha256(
        &self,
        entry: &RegistryExtensionEntry,
        package: &[u8],
    ) -> Result<bool, PluginError> {
        verify_sha256_hex(package, &entry.sha256)
    }

    /// The trust badge a registry would attach to an entry.
    pub fn badge_for(&self, entry: &RegistryExtensionEntry) -> TrustBadge {
        if self.revoked_ids.iter().any(|id| id == &entry.id) {
            TrustBadge::Revoked
        } else if entry.signature.is_some() {
            if self.public_key_pem.is_some() {
                TrustBadge::OfficialVerified
            } else {
                TrustBadge::CommunitySigned
            }
        } else {
            TrustBadge::LocalUnverified
        }
    }

    /// Compute the SHA-256 of a package (helper for previews).
    pub fn package_sha256(package: &[u8]) -> String {
        sha256_hex(package)
    }
}

/// Parsed `revoked.json`, blocking installation and auto-disabling installed plugins whose id
/// or package hash appears here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevocationList {
    /// Revoked plugin ids.
    pub revoked_ids: Vec<String>,
    /// Revoked lowercase-hex SHA-256 package hashes.
    pub revoked_sha256: Vec<String>,
}

impl RevocationList {
    /// Parse `revoked.json`. Accepts several shapes for robustness:
    /// - `{ "revokedIds": [...], "revokedSha256": [...] }`
    /// - `{ "revoked_ids": [...], "revoked_sha256": [...] }`
    /// - `{ "revoked": [ { "id": "...", "sha256": "..." }, ... ] }`
    /// - a bare array of ids: `["id.a", "id.b"]`
    pub fn parse(raw: &str) -> Result<RevocationList, PluginError> {
        let value: serde_json::Value = serde_json::from_str(raw)?;
        let mut list = RevocationList::default();

        match value {
            serde_json::Value::Array(items) => {
                for item in items {
                    if let Some(id) = item.as_str() {
                        list.revoked_ids.push(id.to_string());
                    }
                }
            }
            serde_json::Value::Object(map) => {
                for key in ["revokedIds", "revoked_ids", "ids"] {
                    if let Some(serde_json::Value::Array(items)) = map.get(key) {
                        for item in items {
                            if let Some(id) = item.as_str() {
                                list.revoked_ids.push(id.to_string());
                            }
                        }
                    }
                }
                for key in ["revokedSha256", "revoked_sha256", "hashes"] {
                    if let Some(serde_json::Value::Array(items)) = map.get(key) {
                        for item in items {
                            if let Some(hash) = item.as_str() {
                                list.revoked_sha256.push(hash.to_ascii_lowercase());
                            }
                        }
                    }
                }
                if let Some(serde_json::Value::Array(items)) = map.get("revoked") {
                    for item in items {
                        match item {
                            serde_json::Value::String(id) => list.revoked_ids.push(id.clone()),
                            serde_json::Value::Object(entry) => {
                                if let Some(id) = entry.get("id").and_then(|v| v.as_str()) {
                                    list.revoked_ids.push(id.to_string());
                                }
                                if let Some(hash) = entry.get("sha256").and_then(|v| v.as_str()) {
                                    list.revoked_sha256.push(hash.to_ascii_lowercase());
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {
                return Err(PluginError::InvalidManifest(
                    "revoked.json must be an object or array".to_string(),
                ));
            }
        }

        Ok(list)
    }

    /// Whether a plugin id is revoked.
    pub fn is_id_revoked(&self, id: &str) -> bool {
        self.revoked_ids.iter().any(|candidate| candidate == id)
    }

    /// Whether a package hash is revoked (case-insensitive).
    pub fn is_hash_revoked(&self, hex_hash: &str) -> bool {
        self.revoked_sha256
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(hex_hash))
    }

    /// Whether a plugin is revoked by id or by package hash.
    pub fn is_revoked(&self, id: &str, hex_hash: &str) -> bool {
        self.is_id_revoked(id) || self.is_hash_revoked(hex_hash)
    }
}
