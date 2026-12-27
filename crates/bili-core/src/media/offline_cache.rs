// Offline DASH media cache manager with atomic JSON manifest persistence.
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::common::now_unix_secs;
use crate::error::BiliError;

const MANIFEST_FILENAME: &str = "manifest.json";
const MEDIA_DIR_NAME: &str = "media";

/// Lifecycle state of an offline download task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfflineTaskState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed(String),
}

/// Persistent metadata record for a cached video/audio DASH asset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineEntry {
    pub bvid: String,
    pub cid: u64,
    pub title: String,
    pub up_name: String,
    pub quality_label: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub video_rel_path: Option<String>,
    pub audio_rel_path: Option<String>,
    pub danmaku_rel_path: Option<String>,
    pub state: OfflineTaskState,
    pub updated_at_secs: u64,
}

/// Aggregated offline storage usage statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineStorageSummary {
    pub completed_bytes: u64,
    pub in_progress_bytes: u64,
    pub completed_count: usize,
    pub active_count: usize,
}

/// Resolved absolute paths to completed offline DASH `.m4s` files and optional danmaku XML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineMediaPaths {
    pub video_path: PathBuf,
    pub audio_path: PathBuf,
    pub danmaku_path: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct OfflineManifest {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: BTreeMap<String, OfflineEntry>,
}

/// Manages offline DASH video/audio/danmaku assets and an atomic `manifest.json` index.
#[derive(Clone, Debug)]
pub struct OfflineCacheManager {
    root_dir: PathBuf,
    manifest: OfflineManifest,
}

impl OfflineCacheManager {
    /// Opens an existing cache directory or initializes a fresh empty cache root.
    pub fn open(root_dir: impl Into<PathBuf>) -> Result<Self, BiliError> {
        let root_dir = root_dir.into();
        fs::create_dir_all(&root_dir)?;
        let manifest_path = root_dir.join(MANIFEST_FILENAME);
        let manifest = match fs::read(&manifest_path) {
            Ok(bytes) => serde_json::from_slice::<OfflineManifest>(&bytes)?,
            Err(err) if err.kind() == ErrorKind::NotFound => OfflineManifest {
                version: 1,
                entries: BTreeMap::new(),
            },
            Err(err) => return Err(BiliError::Io(err)),
        };

        Ok(Self { root_dir, manifest })
    }

    /// Returns the cache root directory path.
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Lists all entries sorted by `(updated_at_secs desc, bvid, cid)`.
    pub fn list_entries(&self) -> Vec<OfflineEntry> {
        let mut items: Vec<OfflineEntry> = self.manifest.entries.values().cloned().collect();
        items.sort_by(|a, b| {
            b.updated_at_secs
                .cmp(&a.updated_at_secs)
                .then_with(|| a.bvid.cmp(&b.bvid))
                .then_with(|| a.cid.cmp(&b.cid))
        });
        items
    }

    /// Looks up a cached entry by `(bvid, cid)`.
    pub fn get(&self, bvid: &str, cid: u64) -> Option<&OfflineEntry> {
        let key = entry_key(bvid, cid).ok()?;
        self.manifest.entries.get(&key)
    }

    /// Enqueues a new offline download task (or resets an existing non-completed task).
    pub fn enqueue(
        &mut self,
        bvid: impl Into<String>,
        cid: u64,
        title: impl Into<String>,
        up_name: impl Into<String>,
        quality_label: impl Into<String>,
        total_bytes: u64,
    ) -> Result<OfflineEntry, BiliError> {
        let bvid = bvid.into();
        let key = entry_key(&bvid, cid)?;
        let entry = OfflineEntry {
            bvid,
            cid,
            title: title.into(),
            up_name: up_name.into(),
            quality_label: quality_label.into(),
            total_bytes,
            downloaded_bytes: 0,
            video_rel_path: None,
            audio_rel_path: None,
            danmaku_rel_path: None,
            state: OfflineTaskState::Queued,
            updated_at_secs: now_unix_secs(),
        };
        self.manifest.entries.insert(key, entry.clone());
        self.persist_manifest()?;
        Ok(entry)
    }

    /// Pauses a queued or downloading task.
    pub fn pause(&mut self, bvid: &str, cid: u64) -> Result<(), BiliError> {
        let key = entry_key(bvid, cid)?;
        let entry = self
            .manifest
            .entries
            .get_mut(&key)
            .ok_or_else(|| BiliError::Cache(format!("offline entry not found: {key}")))?;
        if entry.state == OfflineTaskState::Completed {
            return Err(BiliError::Cache(format!(
                "cannot pause completed entry: {key}"
            )));
        }
        entry.state = OfflineTaskState::Paused;
        entry.updated_at_secs = now_unix_secs();
        self.persist_manifest()
    }

    /// Resumes a paused, queued, or failed task into `Downloading`.
    pub fn resume(&mut self, bvid: &str, cid: u64) -> Result<(), BiliError> {
        let key = entry_key(bvid, cid)?;
        let entry = self
            .manifest
            .entries
            .get_mut(&key)
            .ok_or_else(|| BiliError::Cache(format!("offline entry not found: {key}")))?;
        if entry.state == OfflineTaskState::Completed {
            return Ok(());
        }
        entry.state = OfflineTaskState::Downloading;
        entry.updated_at_secs = now_unix_secs();
        self.persist_manifest()
    }

    /// Records byte download progress for an active task.
    pub fn record_progress(
        &mut self,
        bvid: &str,
        cid: u64,
        downloaded: u64,
        total: u64,
    ) -> Result<(), BiliError> {
        let key = entry_key(bvid, cid)?;
        let entry = self
            .manifest
            .entries
            .get_mut(&key)
            .ok_or_else(|| BiliError::Cache(format!("offline entry not found: {key}")))?;
        entry.downloaded_bytes = downloaded;
        entry.total_bytes = total.max(downloaded);
        if matches!(
            entry.state,
            OfflineTaskState::Queued | OfflineTaskState::Downloading
        ) {
            entry.state = OfflineTaskState::Downloading;
        }
        entry.updated_at_secs = now_unix_secs();
        self.persist_manifest()
    }

    /// Marks an entry as failed with a diagnostic reason.
    pub fn mark_failed(
        &mut self,
        bvid: &str,
        cid: u64,
        reason: impl Into<String>,
    ) -> Result<(), BiliError> {
        let key = entry_key(bvid, cid)?;
        let entry = self
            .manifest
            .entries
            .get_mut(&key)
            .ok_or_else(|| BiliError::Cache(format!("offline entry not found: {key}")))?;
        entry.state = OfflineTaskState::Failed(reason.into());
        entry.updated_at_secs = now_unix_secs();
        self.persist_manifest()
    }

    /// Writes local `video.m4s` and `audio.m4s` files atomically and marks the entry completed.
    pub fn mark_completed(
        &mut self,
        bvid: &str,
        cid: u64,
        video_bytes: &[u8],
        audio_bytes: &[u8],
    ) -> Result<OfflineMediaPaths, BiliError> {
        let key = entry_key(bvid, cid)?;
        if !self.manifest.entries.contains_key(&key) {
            return Err(BiliError::Cache(format!("offline entry not found: {key}")));
        }

        let item_dir = self.root_dir.join(MEDIA_DIR_NAME).join(&key);
        fs::create_dir_all(&item_dir)?;

        let video_rel = format!("{MEDIA_DIR_NAME}/{key}/video.m4s");
        let audio_rel = format!("{MEDIA_DIR_NAME}/{key}/audio.m4s");
        let video_path = self.root_dir.join(&video_rel);
        let audio_path = self.root_dir.join(&audio_rel);

        write_file_atomic(&video_path, video_bytes)?;
        write_file_atomic(&audio_path, audio_bytes)?;

        let total = (video_bytes.len() as u64).saturating_add(audio_bytes.len() as u64);
        let danmaku_path = if let Some(entry) = self.manifest.entries.get_mut(&key) {
            entry.video_rel_path = Some(video_rel);
            entry.audio_rel_path = Some(audio_rel);
            entry.total_bytes = total;
            entry.downloaded_bytes = total;
            entry.state = OfflineTaskState::Completed;
            entry.updated_at_secs = now_unix_secs();
            entry
                .danmaku_rel_path
                .as_ref()
                .map(|rel| self.root_dir.join(rel))
                .filter(|p| p.is_file())
        } else {
            None
        };

        self.persist_manifest()?;

        Ok(OfflineMediaPaths {
            video_path,
            audio_path,
            danmaku_path,
        })
    }

    /// Stores offline danmaku XML bytes alongside an existing offline entry.
    pub fn save_danmaku(
        &mut self,
        bvid: &str,
        cid: u64,
        xml_bytes: &[u8],
    ) -> Result<PathBuf, BiliError> {
        let key = entry_key(bvid, cid)?;
        if !self.manifest.entries.contains_key(&key) {
            return Err(BiliError::Cache(format!("offline entry not found: {key}")));
        }

        let item_dir = self.root_dir.join(MEDIA_DIR_NAME).join(&key);
        fs::create_dir_all(&item_dir)?;
        let dm_rel = format!("{MEDIA_DIR_NAME}/{key}/danmaku.xml");
        let dm_path = self.root_dir.join(&dm_rel);
        write_file_atomic(&dm_path, xml_bytes)?;

        if let Some(entry) = self.manifest.entries.get_mut(&key) {
            entry.danmaku_rel_path = Some(dm_rel);
            entry.updated_at_secs = now_unix_secs();
        }
        self.persist_manifest()?;
        Ok(dm_path)
    }

    /// Removes the task from the manifest and deletes all local files for `(bvid, cid)`.
    pub fn cancel_and_delete(&mut self, bvid: &str, cid: u64) -> Result<bool, BiliError> {
        let key = entry_key(bvid, cid)?;
        let existed = self.manifest.entries.remove(&key).is_some();

        let item_dir = self.root_dir.join(MEDIA_DIR_NAME).join(&key);
        match fs::remove_dir_all(&item_dir) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(BiliError::Io(err)),
        }

        self.persist_manifest()?;
        Ok(existed)
    }

    /// Computes aggregate completed and in-progress cache footprint and task counts.
    pub fn storage_summary(&self) -> OfflineStorageSummary {
        let mut summary = OfflineStorageSummary::default();
        for entry in self.manifest.entries.values() {
            match entry.state {
                OfflineTaskState::Completed => {
                    summary.completed_count += 1;
                    summary.completed_bytes = summary
                        .completed_bytes
                        .saturating_add(entry.downloaded_bytes);
                }
                OfflineTaskState::Queued
                | OfflineTaskState::Downloading
                | OfflineTaskState::Paused => {
                    summary.active_count += 1;
                    summary.in_progress_bytes = summary
                        .in_progress_bytes
                        .saturating_add(entry.downloaded_bytes);
                }
                OfflineTaskState::Failed(_) => {
                    summary.in_progress_bytes = summary
                        .in_progress_bytes
                        .saturating_add(entry.downloaded_bytes);
                }
            }
        }
        summary
    }

    /// Resolves local `.m4s` files for a completed entry if both files exist on disk.
    pub fn resolve_offline_files(&self, bvid: &str, cid: u64) -> Option<OfflineMediaPaths> {
        let key = entry_key(bvid, cid).ok()?;
        let entry = self.manifest.entries.get(&key)?;
        if entry.state != OfflineTaskState::Completed {
            return None;
        }
        let video_path = self.root_dir.join(entry.video_rel_path.as_ref()?);
        let audio_path = self.root_dir.join(entry.audio_rel_path.as_ref()?);
        if !video_path.is_file() || !audio_path.is_file() {
            return None;
        }
        let danmaku_path = entry
            .danmaku_rel_path
            .as_ref()
            .map(|rel| self.root_dir.join(rel))
            .filter(|path| path.is_file());

        Some(OfflineMediaPaths {
            video_path,
            audio_path,
            danmaku_path,
        })
    }

    fn persist_manifest(&self) -> Result<(), BiliError> {
        let bytes = serde_json::to_vec_pretty(&self.manifest)?;
        let manifest_path = self.root_dir.join(MANIFEST_FILENAME);
        write_file_atomic(&manifest_path, &bytes)
    }
}

fn entry_key(bvid: &str, cid: u64) -> Result<String, BiliError> {
    let trimmed = bvid.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(BiliError::InvalidInput(format!(
            "unsafe bvid for offline cache: {bvid}"
        )));
    }
    if cid == 0 {
        return Err(BiliError::InvalidInput(
            "cid must be non-zero for offline cache".to_string(),
        ));
    }
    Ok(format!("{trimmed}_{cid}"))
}

fn write_file_atomic(target: &Path, bytes: &[u8]) -> Result<(), BiliError> {
    let parent = target.parent().ok_or_else(|| {
        BiliError::Cache(format!("invalid target path: {}", target.display()))
    })?;
    fs::create_dir_all(parent)?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_path = parent.join(format!("{file_name}.tmp.{}", Uuid::new_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(BiliError::Io(err));
    }

    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(BiliError::Io(err));
    }

    Ok(())
}
