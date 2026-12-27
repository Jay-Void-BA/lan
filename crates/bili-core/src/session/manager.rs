// Ported from jay3-yy/BiliPai (AccountPurposeRouting.kt, BuvidManager.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use tokio::sync::RwLock;

use crate::http::headers::{generate_buvid3, merge_cookie_updates};
use crate::session::store::SessionStore;
use crate::session::types::{
    storage_key_for_sessdata, validate_storage_key, AccessTokenPlatform, AccountCookieSession,
    AccountPurpose, AccountSessionIdentity, AccountSummary, CookieMap, SessionVault, StoreError,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenSession {
    pub storage_key: Option<String>,
    pub mid: Option<u64>,
    pub generation: u64,
    pub cookies: CookieMap,
    pub purpose: AccountPurpose,
    pub buvid3: String,
}

impl FrozenSession {
    pub fn csrf(&self) -> Option<&str> {
        self.cookies
            .get("bili_jct")
            .map(String::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }
}

struct ManagerState {
    vault: SessionVault,
    cookie_jars: BTreeMap<String, CookieMap>,
    guest_buvid3: String,
}

struct SessionManagerInner {
    store: Arc<dyn SessionStore>,
    state: RwLock<ManagerState>,
    wuzhi_activated: Mutex<HashSet<String>>,
}

#[derive(Clone)]
pub struct SessionManager {
    inner: Arc<SessionManagerInner>,
}

impl SessionManager {
    pub fn new(store: Arc<dyn SessionStore>) -> Self {
        Self {
            inner: Arc::new(SessionManagerInner {
                store,
                state: RwLock::new(ManagerState {
                    vault: SessionVault::default(),
                    cookie_jars: BTreeMap::new(),
                    guest_buvid3: generate_buvid3(),
                }),
                wuzhi_activated: Mutex::new(HashSet::new()),
            }),
        }
    }

    pub fn store(&self) -> &Arc<dyn SessionStore> {
        &self.inner.store
    }

    pub async fn load(&self) -> Result<(), StoreError> {
        let Some(mut vault) = self.inner.store.load_vault().await? else {
            return Ok(());
        };

        let mut cookie_jars = BTreeMap::new();
        let mut vault_dirty = false;

        let keys: Vec<String> = vault.accounts.keys().cloned().collect();
        for key in keys {
            let mut jar = match self.inner.store.load_cookie_jar(&key).await? {
                Some(existing) => existing,
                None => vault
                    .accounts
                    .get(&key)
                    .map(AccountCookieSession::seed_cookie_map)
                    .unwrap_or_default(),
            };

            let buvid3 = match vault.buvid3_bindings.get(&key) {
                Some(existing) if !existing.trim().is_empty() => existing.clone(),
                _ => {
                    let bound = jar
                        .get("buvid3")
                        .map(String::as_str)
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map_or_else(generate_buvid3, str::to_string);
                    vault.buvid3_bindings.insert(key.clone(), bound.clone());
                    vault_dirty = true;
                    bound
                }
            };
            jar.entry("buvid3".to_string()).or_insert(buvid3);
            cookie_jars.insert(key, jar);
        }

        if vault_dirty {
            self.inner.store.save_vault(&vault).await?;
        }

        let mut state = self.inner.state.write().await;
        state.vault = vault;
        state.cookie_jars = cookie_jars;
        Ok(())
    }

    pub async fn current_identity(&self) -> AccountSessionIdentity {
        let state = self.inner.state.read().await;
        identity_from_vault(&state.vault)
    }

    pub async fn is_current_identity(&self, identity: AccountSessionIdentity) -> bool {
        self.current_identity().await == identity
    }

    pub async fn active_session(&self) -> Option<AccountCookieSession> {
        let state = self.inner.state.read().await;
        let key = state.vault.active_key.as_ref()?;
        state.vault.accounts.get(key).cloned()
    }

    pub async fn active_storage_key(&self) -> Option<String> {
        self.inner.state.read().await.vault.active_key.clone()
    }

    pub async fn account_cookie_jar(&self, storage_key: &str) -> Option<CookieMap> {
        let state = self.inner.state.read().await;
        if !state.vault.accounts.contains_key(storage_key) {
            return None;
        }
        let mut jar = state
            .cookie_jars
            .get(storage_key)
            .cloned()
            .or_else(|| {
                state
                    .vault
                    .accounts
                    .get(storage_key)
                    .map(AccountCookieSession::seed_cookie_map)
            })?;
        if let Some(bound) = state.vault.buvid3_bindings.get(storage_key) {
            jar.entry("buvid3".to_string())
                .or_insert_with(|| bound.clone());
        }
        Some(jar)
    }

    pub async fn list_accounts(&self) -> Vec<AccountCookieSession> {
        self.inner
            .state
            .read()
            .await
            .vault
            .accounts
            .values()
            .cloned()
            .collect()
    }

    pub async fn purpose_routes(&self) -> BTreeMap<AccountPurpose, String> {
        self.inner.state.read().await.vault.purpose_routes.clone()
    }

    pub async fn buvid3_for(&self, storage_key: &str) -> Option<String> {
        self.inner
            .state
            .read()
            .await
            .vault
            .buvid3_bindings
            .get(storage_key)
            .cloned()
    }

    pub async fn upsert_and_activate(
        &self,
        mut session: AccountCookieSession,
        mut cookies: CookieMap,
    ) -> Result<AccountSessionIdentity, StoreError> {
        if session.storage_key.is_empty() {
            session.storage_key = storage_key_for_sessdata(&session.sess_data);
        }
        validate_storage_key(&session.storage_key)?;

        let mut state = self.inner.state.write().await;
        let mut next_vault = state.vault.clone();

        let key = session.storage_key.clone();
        let bound_buvid3 = match next_vault.buvid3_bindings.get(&key) {
            Some(existing) if !existing.trim().is_empty() => existing.clone(),
            _ => cookies
                .get("buvid3")
                .map(String::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map_or_else(generate_buvid3, str::to_string),
        };
        next_vault
            .buvid3_bindings
            .insert(key.clone(), bound_buvid3.clone());
        cookies.insert("buvid3".to_string(), bound_buvid3);

        if !session.sess_data.is_empty() {
            cookies
                .entry("SESSDATA".to_string())
                .or_insert_with(|| session.sess_data.clone());
        }
        if !session.bili_jct.is_empty() {
            cookies
                .entry("bili_jct".to_string())
                .or_insert_with(|| session.bili_jct.clone());
        }
        if !session.dede_user_id.is_empty() {
            cookies
                .entry("DedeUserID".to_string())
                .or_insert_with(|| session.dede_user_id.clone());
        } else if session.mid > 0 {
            cookies
                .entry("DedeUserID".to_string())
                .or_insert_with(|| session.mid.to_string());
        }

        next_vault.accounts.insert(key.clone(), session);
        next_vault.active_key = Some(key.clone());
        next_vault.generation = next_vault.generation.saturating_add(1);

        self.inner.store.save_cookie_jar(&key, &cookies).await?;
        self.inner.store.save_vault(&next_vault).await?;

        let identity = identity_from_vault(&next_vault);
        state.vault = next_vault;
        state.cookie_jars.insert(key, cookies);
        Ok(identity)
    }

    pub async fn switch_active(
        &self,
        storage_key: &str,
    ) -> Result<AccountSessionIdentity, StoreError> {
        let mut state = self.inner.state.write().await;
        if !state.vault.accounts.contains_key(storage_key) {
            return Err(StoreError::InvalidKey(format!(
                "account not found: {storage_key}"
            )));
        }

        let mut next_vault = state.vault.clone();
        next_vault.active_key = Some(storage_key.to_string());
        next_vault.generation = next_vault.generation.saturating_add(1);
        self.inner.store.save_vault(&next_vault).await?;

        let identity = identity_from_vault(&next_vault);
        state.vault = next_vault;
        Ok(identity)
    }

    pub async fn switch_active_mid(&self, mid: u64) -> Result<AccountSessionIdentity, StoreError> {
        let storage_key = self.find_storage_key_by_mid(mid).await?;
        self.switch_active(&storage_key).await
    }

    pub async fn assign_purpose(
        &self,
        purpose: AccountPurpose,
        mid: Option<u64>,
    ) -> Result<(), StoreError> {
        let storage_key = match mid {
            Some(target_mid) => Some(self.find_storage_key_by_mid(target_mid).await?),
            None => None,
        };
        self.set_purpose_route(purpose, storage_key).await
    }

    pub async fn remove_account(&self, mid: u64) -> Result<AccountSessionIdentity, StoreError> {
        let mut state = self.inner.state.write().await;
        let removed_key = state
            .vault
            .accounts
            .iter()
            .find(|(_, acct)| acct.mid == mid)
            .map(|(key, _)| key.clone())
            .ok_or_else(|| StoreError::InvalidKey(format!("account not found for mid: {mid}")))?;

        let mut next_vault = state.vault.clone();
        next_vault.accounts.remove(&removed_key);
        next_vault.buvid3_bindings.remove(&removed_key);
        next_vault
            .purpose_routes
            .retain(|_, target| target != &removed_key);
        if next_vault.active_key.as_deref() == Some(removed_key.as_str()) {
            next_vault.active_key = next_vault.accounts.keys().next().cloned();
        }
        next_vault.generation = next_vault.generation.saturating_add(1);

        self.inner.store.delete_cookie_jar(&removed_key).await?;
        self.inner.store.save_vault(&next_vault).await?;

        let identity = identity_from_vault(&next_vault);
        state.vault = next_vault;
        state.cookie_jars.remove(&removed_key);
        self.clear_wuzhi_activated(&removed_key);
        Ok(identity)
    }

    pub async fn export_summaries(&self) -> Vec<AccountSummary> {
        let state = self.inner.state.read().await;
        let active_key = state.vault.active_key.as_deref();
        let mut summaries: Vec<AccountSummary> = state
            .vault
            .accounts
            .iter()
            .map(|(key, acct)| {
                let purposes = AccountPurpose::ALL
                    .into_iter()
                    .filter(|purpose| {
                        state
                            .vault
                            .purpose_routes
                            .get(purpose)
                            .is_some_and(|routed| routed == key)
                    })
                    .collect();
                AccountSummary {
                    mid: acct.mid,
                    uname: acct.uname.clone(),
                    is_active: active_key == Some(key.as_str()),
                    is_tv: acct.access_token_platform == Some(AccessTokenPlatform::Tv),
                    purposes,
                }
            })
            .collect();
        summaries.sort_by_key(|item| (!item.is_active, item.mid));
        summaries
    }

    async fn find_storage_key_by_mid(&self, mid: u64) -> Result<String, StoreError> {
        self.inner
            .state
            .read()
            .await
            .vault
            .accounts
            .iter()
            .find(|(_, acct)| acct.mid == mid)
            .map(|(key, _)| key.clone())
            .ok_or_else(|| StoreError::InvalidKey(format!("account not found for mid: {mid}")))
    }

    pub async fn logout_active(&self) -> Result<AccountSessionIdentity, StoreError> {
        let mut state = self.inner.state.write().await;
        let Some(removed_key) = state.vault.active_key.clone() else {
            return Ok(identity_from_vault(&state.vault));
        };

        let mut next_vault = state.vault.clone();
        next_vault.accounts.remove(&removed_key);
        next_vault.buvid3_bindings.remove(&removed_key);
        next_vault
            .purpose_routes
            .retain(|_, target| target != &removed_key);
        next_vault.active_key = next_vault.accounts.keys().next().cloned();
        next_vault.generation = next_vault.generation.saturating_add(1);

        self.inner.store.delete_cookie_jar(&removed_key).await?;
        self.inner.store.save_vault(&next_vault).await?;

        let identity = identity_from_vault(&next_vault);
        state.vault = next_vault;
        state.cookie_jars.remove(&removed_key);
        self.clear_wuzhi_activated(&removed_key);
        Ok(identity)
    }

    pub async fn set_purpose_route(
        &self,
        purpose: AccountPurpose,
        storage_key: Option<String>,
    ) -> Result<(), StoreError> {
        let mut state = self.inner.state.write().await;
        if let Some(key) = storage_key
            .as_deref()
            .filter(|key| !state.vault.accounts.contains_key(*key))
        {
            return Err(StoreError::InvalidKey(format!("account not found: {key}")));
        }

        let mut next_vault = state.vault.clone();
        match storage_key {
            Some(key) => {
                next_vault.purpose_routes.insert(purpose, key);
            }
            None => {
                next_vault.purpose_routes.remove(&purpose);
            }
        }
        self.inner.store.save_vault(&next_vault).await?;
        state.vault = next_vault;
        Ok(())
    }

    pub async fn freeze_session_for(&self, purpose: AccountPurpose) -> FrozenSession {
        let state = self.inner.state.read().await;
        let routed_key = state
            .vault
            .purpose_routes
            .get(&purpose)
            .filter(|k| state.vault.accounts.contains_key(*k))
            .or_else(|| {
                state
                    .vault
                    .purpose_routes
                    .get(&AccountPurpose::Main)
                    .filter(|k| state.vault.accounts.contains_key(*k))
            })
            .or_else(|| {
                state
                    .vault
                    .active_key
                    .as_ref()
                    .filter(|k| state.vault.accounts.contains_key(*k))
            })
            .cloned();

        if let Some(key) = routed_key {
            let acct = state.vault.accounts.get(&key);
            let mut cookies = state
                .cookie_jars
                .get(&key)
                .cloned()
                .or_else(|| acct.map(AccountCookieSession::seed_cookie_map))
                .unwrap_or_default();
            let buvid3 = state
                .vault
                .buvid3_bindings
                .get(&key)
                .cloned()
                .or_else(|| cookies.get("buvid3").cloned())
                .unwrap_or_else(|| state.guest_buvid3.clone());
            cookies.insert("buvid3".to_string(), buvid3.clone());

            FrozenSession {
                storage_key: Some(key),
                mid: acct.map(|a| a.mid),
                generation: state.vault.generation,
                cookies,
                purpose,
                buvid3,
            }
        } else {
            let mut cookies = CookieMap::new();
            let buvid3 = state.guest_buvid3.clone();
            cookies.insert("buvid3".to_string(), buvid3.clone());
            FrozenSession {
                storage_key: None,
                mid: None,
                generation: state.vault.generation,
                cookies,
                purpose,
                buvid3,
            }
        }
    }

    pub async fn apply_set_cookie_to_frozen(
        &self,
        frozen: &FrozenSession,
        set_cookie_headers: &[String],
    ) -> Result<(), StoreError> {
        if set_cookie_headers.is_empty() {
            return Ok(());
        }
        let Some(ref target_key) = frozen.storage_key else {
            return Ok(());
        };

        let mut state = self.inner.state.write().await;
        if !state.vault.accounts.contains_key(target_key) {
            // Account was logged out while the request was in flight; never resurrect or bleed into another account.
            return Ok(());
        }

        let mut updated_jar = state
            .cookie_jars
            .get(target_key)
            .cloned()
            .or_else(|| {
                state
                    .vault
                    .accounts
                    .get(target_key)
                    .map(AccountCookieSession::seed_cookie_map)
            })
            .unwrap_or_default();

        if !merge_cookie_updates(&mut updated_jar, set_cookie_headers) {
            return Ok(());
        }

        let mut vault_changed = false;
        let mut next_vault = state.vault.clone();
        if let Some(account) = next_vault.accounts.get_mut(target_key) {
            if let Some(sess) = updated_jar
                .get("SESSDATA")
                .filter(|sess| *sess != &account.sess_data)
            {
                account.sess_data = sess.clone();
                vault_changed = true;
            }
            if let Some(jct) = updated_jar
                .get("bili_jct")
                .filter(|jct| *jct != &account.bili_jct)
            {
                account.bili_jct = jct.clone();
                vault_changed = true;
            }
            if let Some(uid) = updated_jar
                .get("DedeUserID")
                .filter(|uid| *uid != &account.dede_user_id)
            {
                account.dede_user_id = uid.clone();
                vault_changed = true;
            }
        }

        self.inner
            .store
            .save_cookie_jar(target_key, &updated_jar)
            .await?;
        if vault_changed {
            self.inner.store.save_vault(&next_vault).await?;
            state.vault = next_vault;
        }
        state
            .cookie_jars
            .insert(target_key.clone(), updated_jar);
        Ok(())
    }

    pub async fn update_session_if_current(
        &self,
        expected_identity: AccountSessionIdentity,
        mut updated_session: AccountCookieSession,
        updated_cookies: Option<CookieMap>,
    ) -> Result<bool, StoreError> {
        let mut state = self.inner.state.write().await;
        if identity_from_vault(&state.vault) != expected_identity {
            return Ok(false);
        }
        let Some(active_key) = state.vault.active_key.clone() else {
            return Ok(false);
        };
        if !state.vault.accounts.contains_key(&active_key) {
            return Ok(false);
        }

        // Preserve stable vault key so purpose routes and in-flight requests remain isolated.
        updated_session.storage_key = active_key.clone();

        let next_jar = updated_cookies.map(|mut cookies| {
            if let Some(bound) = state.vault.buvid3_bindings.get(&active_key) {
                cookies
                    .entry("buvid3".to_string())
                    .or_insert_with(|| bound.clone());
            }
            cookies
        });

        let mut next_vault = state.vault.clone();
        next_vault.accounts.insert(active_key.clone(), updated_session);

        if let Some(ref jar) = next_jar {
            self.inner.store.save_cookie_jar(&active_key, jar).await?;
        }
        self.inner.store.save_vault(&next_vault).await?;

        state.vault = next_vault;
        if let Some(jar) = next_jar {
            state.cookie_jars.insert(active_key, jar);
        }
        Ok(true)
    }

    pub fn mark_wuzhi_activated(&self, storage_key: &str) -> bool {
        let mut guard = self
            .inner
            .wuzhi_activated
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.insert(storage_key.to_string())
    }

    pub fn clear_wuzhi_activated(&self, storage_key: &str) {
        let mut guard = self
            .inner
            .wuzhi_activated
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.remove(storage_key);
    }
}

fn identity_from_vault(vault: &SessionVault) -> AccountSessionIdentity {
    let mid = vault
        .active_key
        .as_ref()
        .and_then(|key| vault.accounts.get(key))
        .map(|acct| acct.mid);
    AccountSessionIdentity {
        mid,
        generation: vault.generation,
    }
}
