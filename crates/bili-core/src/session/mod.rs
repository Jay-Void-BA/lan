// Ported from jay3-yy/BiliPai (AccountCookieSession.kt, AccountPurpose.kt, AccountSessionStore.kt, AccountPurposeRouting.kt, BuvidManager.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

pub mod manager;
pub mod store;
pub mod types;

pub use manager::{FrozenSession, SessionManager};
pub use store::{FileCipherSessionStore, MemorySessionStore, SessionStore};
pub use types::{
    storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession, AccountPurpose,
    AccountSession, AccountSessionIdentity, AccountSummary, CookieMap, SessionVault, StoreError,
};
