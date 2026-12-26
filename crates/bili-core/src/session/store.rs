// Ported from jay3-yy/BiliPai (AccountSessionStore.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use async_trait::async_trait;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::auth::wbi::WbiKeys;
use crate::session::types::{validate_storage_key, CookieMap, SessionVault, StoreError};

const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
const VAULT_FILE: &str = "vault.enc";
const WBI_CACHE_FILE: &str = "wbi_cache.enc";

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn load_vault(&self) -> Result<Option<SessionVault>, StoreError>;
    async fn save_vault(&self, vault: &SessionVault) -> Result<(), StoreError>;
    async fn load_cookie_jar(&self, storage_key: &str) -> Result<Option<CookieMap>, StoreError>;
    async fn save_cookie_jar(
        &self,
        storage_key: &str,
        cookies: &CookieMap,
    ) -> Result<(), StoreError>;
    async fn delete_cookie_jar(&self, storage_key: &str) -> Result<(), StoreError>;
    async fn load_wbi_cache(&self) -> Result<Option<WbiKeys>, StoreError>;
    async fn save_wbi_cache(&self, keys: &WbiKeys) -> Result<(), StoreError>;
}

#[derive(Default)]
struct MemoryStoreState {
    vault: Option<SessionVault>,
    cookie_jars: BTreeMap<String, CookieMap>,
    wbi_cache: Option<WbiKeys>,
}

#[derive(Clone, Default)]
pub struct MemorySessionStore {
    state: Arc<RwLock<MemoryStoreState>>,
}

impl MemorySessionStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SessionStore for MemorySessionStore {
    async fn load_vault(&self) -> Result<Option<SessionVault>, StoreError> {
        Ok(self.state.read().await.vault.clone())
    }

    async fn save_vault(&self, vault: &SessionVault) -> Result<(), StoreError> {
        self.state.write().await.vault = Some(vault.clone());
        Ok(())
    }

    async fn load_cookie_jar(&self, storage_key: &str) -> Result<Option<CookieMap>, StoreError> {
        validate_storage_key(storage_key)?;
        Ok(self.state.read().await.cookie_jars.get(storage_key).cloned())
    }

    async fn save_cookie_jar(
        &self,
        storage_key: &str,
        cookies: &CookieMap,
    ) -> Result<(), StoreError> {
        validate_storage_key(storage_key)?;
        self.state
            .write()
            .await
            .cookie_jars
            .insert(storage_key.to_string(), cookies.clone());
        Ok(())
    }

    async fn delete_cookie_jar(&self, storage_key: &str) -> Result<(), StoreError> {
        validate_storage_key(storage_key)?;
        self.state.write().await.cookie_jars.remove(storage_key);
        Ok(())
    }

    async fn load_wbi_cache(&self) -> Result<Option<WbiKeys>, StoreError> {
        Ok(self.state.read().await.wbi_cache.clone())
    }

    async fn save_wbi_cache(&self, keys: &WbiKeys) -> Result<(), StoreError> {
        self.state.write().await.wbi_cache = Some(keys.clone());
        Ok(())
    }
}

#[derive(Clone)]
pub struct FileCipherSessionStore {
    dir: PathBuf,
    master_key: [u8; 32],
}

impl FileCipherSessionStore {
    pub fn new(dir: PathBuf, master_key: [u8; 32]) -> Self {
        Self { dir, master_key }
    }

    fn cookie_jar_filename(storage_key: &str) -> Result<String, StoreError> {
        validate_storage_key(storage_key)?;
        Ok(format!("cookies_{storage_key}.enc"))
    }

    fn encrypt_json<T: Serialize>(&self, value: &T) -> Result<Vec<u8>, StoreError> {
        let plaintext = serde_json::to_vec(value)?;
        let cipher = Aes256Gcm::new_from_slice(&self.master_key)
            .map_err(|err| StoreError::DecryptionFailed(err.to_string()))?;

        let mut nonce_bytes = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_slice())
            .map_err(|err| StoreError::Other(format!("AES-256-GCM encrypt failed: {err}")))?;

        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    fn decrypt_json<T: DeserializeOwned>(&self, payload: &[u8]) -> Result<T, StoreError> {
        if payload.len() < NONCE_LEN + TAG_LEN {
            return Err(StoreError::DecryptionFailed(
                "encrypted payload shorter than nonce and auth tag".to_string(),
            ));
        }

        let (nonce_bytes, ciphertext) = payload.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new_from_slice(&self.master_key)
            .map_err(|err| StoreError::DecryptionFailed(err.to_string()))?;
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| StoreError::DecryptionFailed("AES-256-GCM authentication failed".to_string()))?;
        let value = serde_json::from_slice(&plaintext)?;
        Ok(value)
    }

    async fn read_encrypted<T: DeserializeOwned>(
        &self,
        filename: &str,
    ) -> Result<Option<T>, StoreError> {
        let path = self.dir.join(filename);
        let payload = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(StoreError::Io(err)),
        };
        // Never delete or overwrite `path` on decryption or JSON failure.
        let value = self.decrypt_json(&payload)?;
        Ok(Some(value))
    }

    async fn write_encrypted_atomic<T: Serialize>(
        &self,
        filename: &str,
        value: &T,
    ) -> Result<(), StoreError> {
        let encoded = self.encrypt_json(value)?;
        tokio::fs::create_dir_all(&self.dir).await?;

        let target_path = self.dir.join(filename);
        let tmp_path = self.dir.join(format!("{filename}.tmp.{}", Uuid::new_v4()));

        let write_result = write_and_sync_file(&tmp_path, &encoded).await;
        if let Err(err) = write_result {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(err);
        }

        if let Err(err) = tokio::fs::rename(&tmp_path, &target_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(StoreError::Io(err));
        }

        Ok(())
    }
}

async fn write_and_sync_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let mut file = tokio::fs::File::create(path).await?;
    file.write_all(bytes).await?;
    file.sync_all().await?;
    Ok(())
}

#[async_trait]
impl SessionStore for FileCipherSessionStore {
    async fn load_vault(&self) -> Result<Option<SessionVault>, StoreError> {
        self.read_encrypted(VAULT_FILE).await
    }

    async fn save_vault(&self, vault: &SessionVault) -> Result<(), StoreError> {
        self.write_encrypted_atomic(VAULT_FILE, vault).await
    }

    async fn load_cookie_jar(&self, storage_key: &str) -> Result<Option<CookieMap>, StoreError> {
        let filename = Self::cookie_jar_filename(storage_key)?;
        self.read_encrypted(&filename).await
    }

    async fn save_cookie_jar(
        &self,
        storage_key: &str,
        cookies: &CookieMap,
    ) -> Result<(), StoreError> {
        let filename = Self::cookie_jar_filename(storage_key)?;
        self.write_encrypted_atomic(&filename, cookies).await
    }

    async fn delete_cookie_jar(&self, storage_key: &str) -> Result<(), StoreError> {
        let filename = Self::cookie_jar_filename(storage_key)?;
        let path = self.dir.join(filename);
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(StoreError::Io(err)),
        }
    }

    async fn load_wbi_cache(&self) -> Result<Option<WbiKeys>, StoreError> {
        self.read_encrypted(WBI_CACHE_FILE).await
    }

    async fn save_wbi_cache(&self, keys: &WbiKeys) -> Result<(), StoreError> {
        self.write_encrypted_atomic(WBI_CACHE_FILE, keys).await
    }
}
