//! Per-account (`mid: u64`, `0` = guest) isolated JSON key-value storage with a 256 KiB quota
//! and atomic temp-file + rename persistence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::PluginError;

/// Default storage quota: 256 KiB.
pub const DEFAULT_STORAGE_QUOTA: usize = 256 * 1024;

/// Atomic write helper (temp file in the same directory, then rename over the target).
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), PluginError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    let mut tmp = path.to_path_buf();
    tmp.set_file_name(format!(".{file_name}.tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Per-(plugin, account) JSON key-value store.
#[derive(Debug, Clone)]
pub struct PluginStorage {
    path: PathBuf,
    quota: usize,
    data: BTreeMap<String, String>,
}

impl PluginStorage {
    /// Open (or create) the storage for `plugin_id` under account `mid` inside `root_dir`.
    pub fn open(root_dir: impl AsRef<Path>, plugin_id: &str, mid: u64) -> Result<Self, PluginError> {
        Self::open_with_quota(root_dir, plugin_id, mid, DEFAULT_STORAGE_QUOTA)
    }

    /// Open storage with a custom quota (bytes).
    pub fn open_with_quota(
        root_dir: impl AsRef<Path>,
        plugin_id: &str,
        mid: u64,
        quota: usize,
    ) -> Result<Self, PluginError> {
        let component = safe_component(plugin_id)?;
        let path = root_dir
            .as_ref()
            .join("storage")
            .join(component)
            .join(format!("{mid}.json"));

        let data = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            if raw.trim().is_empty() {
                BTreeMap::new()
            } else {
                serde_json::from_str::<BTreeMap<String, String>>(&raw)?
            }
        } else {
            BTreeMap::new()
        };

        Ok(PluginStorage { path, quota, data })
    }

    /// Storage file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Quota in bytes.
    pub fn quota(&self) -> usize {
        self.quota
    }

    /// Read a value.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.data.get(key).map(String::as_str)
    }

    /// Write a value, enforcing the quota atomically (the write is reverted on overflow).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), PluginError> {
        if key.is_empty() {
            return Err(PluginError::StorageError(
                "storage key must not be empty".to_string(),
            ));
        }
        let previous = self.data.insert(key.to_string(), value.to_string());
        if self.serialized_len()? > self.quota {
            match previous {
                Some(old) => {
                    self.data.insert(key.to_string(), old);
                }
                None => {
                    self.data.remove(key);
                }
            }
            return Err(PluginError::StorageError(format!(
                "storage quota of {} bytes exceeded",
                self.quota
            )));
        }
        self.persist()?;
        Ok(())
    }

    /// Delete a key. Returns whether it existed.
    pub fn delete(&mut self, key: &str) -> Result<bool, PluginError> {
        let existed = self.data.remove(key).is_some();
        if existed {
            self.persist()?;
        }
        Ok(existed)
    }

    /// Iterate over keys.
    pub fn keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.data.keys().map(String::as_str)
    }

    /// Number of keys.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the store has no keys.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Current serialized size in bytes.
    pub fn len_bytes(&self) -> usize {
        self.serialized_len().unwrap_or(0)
    }

    /// Remove all keys and persist.
    pub fn clear(&mut self) -> Result<(), PluginError> {
        self.data.clear();
        self.persist()
    }

    fn serialized_len(&self) -> Result<usize, PluginError> {
        let bytes = serde_json::to_vec(&self.data)?;
        Ok(bytes.len())
    }

    fn persist(&self) -> Result<(), PluginError> {
        let bytes = serde_json::to_vec_pretty(&self.data)?;
        atomic_write(&self.path, &bytes)
    }
}

/// Reject plugin ids that could escape the storage root.
fn safe_component(plugin_id: &str) -> Result<&str, PluginError> {
    if plugin_id.is_empty()
        || plugin_id.contains('/')
        || plugin_id.contains('\\')
        || plugin_id.contains("..")
        || plugin_id == "."
    {
        return Err(PluginError::StorageError(format!(
            "unsafe plugin id for storage path: {plugin_id}"
        )));
    }
    Ok(plugin_id)
}
