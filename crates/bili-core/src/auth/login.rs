// Ported from jay3-yy/BiliPai (SessionRepository.kt, LoginViewModel.kt, TokenRefreshHelper.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;
use url::Url;

use crate::auth::app_sign::{sign_encoded, AppCredential};
use crate::auth::cookie_import::parse_login_cookie_header;
use crate::auth::wbi::{encode_rfc3986, now_sec};
use crate::error::CoreError;
use crate::http::{merge_cookie_updates, BiliHttpClient, RequestHeaderProfile};
use crate::session::{
    storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession, CookieMap,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrCodeChallenge {
    pub url: String,
    pub token: String,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrPollState {
    Waiting,
    ScannedUnconfirmed,
    Expired,
    Confirmed(AccountCookieSession),
}

#[derive(Clone)]
pub struct AuthService {
    http: BiliHttpClient,
    refresh_lock: Arc<Mutex<()>>,
}

impl AuthService {
    pub fn new(http: BiliHttpClient) -> Self {
        Self {
            http,
            refresh_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn request_tv_qr(&self) -> Result<QrCodeChallenge, CoreError> {
        let mut params = BTreeMap::new();
        params.insert("local_id".to_string(), "0".to_string());
        params.insert("ts".to_string(), now_sec().to_string());
        let signed = sign_encoded(params, AppCredential::TV);
        let form: Vec<(String, String)> = signed.into_iter().collect();

        let url = format!(
            "{}/x/passport-tv-login/qrcode/auth_code",
            self.http.config().passport_base
        );
        let (json, _) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let qr_url = json
            .pointer("/data/url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Auth("TV QR response missing data.url".to_string()))?
            .to_string();
        let auth_code = json
            .pointer("/data/auth_code")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Auth("TV QR response missing data.auth_code".to_string()))?
            .to_string();

        Ok(QrCodeChallenge {
            url: qr_url,
            token: auth_code,
        })
    }

    pub async fn poll_tv_qr(&self, auth_code: &str) -> Result<QrPollState, CoreError> {
        let mut params = BTreeMap::new();
        params.insert("auth_code".to_string(), auth_code.to_string());
        params.insert("local_id".to_string(), "0".to_string());
        params.insert("ts".to_string(), now_sec().to_string());
        let signed = sign_encoded(params, AppCredential::TV);
        let form: Vec<(String, String)> = signed.into_iter().collect();

        let url = format!(
            "{}/x/passport-tv-login/qrcode/poll",
            self.http.config().passport_base
        );
        let (json, _) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        match code {
            86039 => Ok(QrPollState::Waiting),
            86090 => Ok(QrPollState::ScannedUnconfirmed),
            86038 => Ok(QrPollState::Expired),
            0 => {
                let cookies = extract_cookie_info_array(&json);
                let sess_data = cookies
                    .get("SESSDATA")
                    .cloned()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| {
                        CoreError::Auth("TV QR confirmation missing SESSDATA".to_string())
                    })?;
                let bili_jct = cookies.get("bili_jct").cloned().unwrap_or_default();
                let mut mid = json
                    .pointer("/data/token_info/mid")
                    .map_or(0, json_u64);
                let access_token = non_empty_str(json.pointer("/data/token_info/access_token"));
                let refresh_token = non_empty_str(json.pointer("/data/token_info/refresh_token"));

                let (nav_mid, uname, face) = self
                    .fetch_nav_profile_best_effort(&cookies)
                    .await
                    .unwrap_or((0, String::new(), String::new()));
                if mid == 0 {
                    mid = nav_mid;
                }
                let dede_user_id = cookies
                    .get("DedeUserID")
                    .cloned()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| {
                        if mid > 0 {
                            mid.to_string()
                        } else {
                            String::new()
                        }
                    });

                let session = AccountCookieSession {
                    storage_key: storage_key_for_sessdata(&sess_data),
                    mid,
                    uname,
                    face,
                    sess_data,
                    bili_jct,
                    dede_user_id,
                    access_token,
                    refresh_token,
                    access_token_platform: Some(AccessTokenPlatform::Tv),
                    web_refresh_token: None,
                    updated_at_ms: now_ms(),
                };

                self.http
                    .sessions()
                    .upsert_and_activate(session.clone(), cookies)
                    .await?;
                Ok(QrPollState::Confirmed(session))
            }
            _ => Err(CoreError::Api { code, message }),
        }
    }

    pub async fn request_web_qr(&self) -> Result<QrCodeChallenge, CoreError> {
        let url = format!(
            "{}/x/passport-login/web/qrcode/generate",
            self.http.config().passport_base
        );
        let (json, _) = self
            .http
            .execute_anonymous_get(&url, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let qr_url = json
            .pointer("/data/url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Auth("Web QR response missing data.url".to_string()))?
            .to_string();
        let qrcode_key = json
            .pointer("/data/qrcode_key")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::Auth("Web QR response missing data.qrcode_key".to_string()))?
            .to_string();

        Ok(QrCodeChallenge {
            url: qr_url,
            token: qrcode_key,
        })
    }

    pub async fn poll_web_qr(&self, qrcode_key: &str) -> Result<QrPollState, CoreError> {
        let url = format!(
            "{}/x/passport-login/web/qrcode/poll?qrcode_key={}",
            self.http.config().passport_base,
            encode_rfc3986(qrcode_key)
        );
        let (json, set_cookies) = self
            .http
            .execute_anonymous_get(&url, RequestHeaderProfile::WebApi)
            .await?;

        let (top_code, top_msg) = response_code_and_message(&json);
        if top_code != 0 {
            return Err(CoreError::Api {
                code: top_code,
                message: top_msg,
            });
        }

        let data_code = json
            .pointer("/data/code")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let data_message = json
            .pointer("/data/message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        match data_code {
            86101 => Ok(QrPollState::Waiting),
            86090 => Ok(QrPollState::ScannedUnconfirmed),
            86038 => Ok(QrPollState::Expired),
            0 => {
                let mut cookies = CookieMap::new();
                merge_cookie_updates(&mut cookies, &set_cookies);

                // Fallback to query parameters embedded in data.url when Set-Cookie headers omit fields.
                if let Some(parsed) = json
                    .pointer("/data/url")
                    .and_then(Value::as_str)
                    .and_then(|redirect_url| Url::parse(redirect_url).ok())
                {
                    for (k, v) in parsed.query_pairs() {
                        if matches!(
                            k.as_ref(),
                            "SESSDATA" | "bili_jct" | "DedeUserID" | "DedeUserID__ckMd5" | "sid"
                        ) && !v.is_empty()
                        {
                            cookies
                                .entry(k.into_owned())
                                .or_insert_with(|| v.into_owned());
                        }
                    }
                }

                let sess_data = cookies
                    .get("SESSDATA")
                    .cloned()
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| {
                        CoreError::Auth("Web QR confirmation missing SESSDATA".to_string())
                    })?;
                let bili_jct = cookies.get("bili_jct").cloned().unwrap_or_default();
                let mut mid = cookies
                    .get("DedeUserID")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
                let web_refresh_token = non_empty_str(json.pointer("/data/refresh_token"));

                let (nav_mid, uname, face) = self
                    .fetch_nav_profile_best_effort(&cookies)
                    .await
                    .unwrap_or((0, String::new(), String::new()));
                if mid == 0 {
                    mid = nav_mid;
                }
                let dede_user_id = cookies
                    .get("DedeUserID")
                    .cloned()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| {
                        if mid > 0 {
                            mid.to_string()
                        } else {
                            String::new()
                        }
                    });

                let session = AccountCookieSession {
                    storage_key: storage_key_for_sessdata(&sess_data),
                    mid,
                    uname,
                    face,
                    sess_data,
                    bili_jct,
                    dede_user_id,
                    access_token: None,
                    refresh_token: None,
                    access_token_platform: None,
                    web_refresh_token,
                    updated_at_ms: now_ms(),
                };

                self.http
                    .sessions()
                    .upsert_and_activate(session.clone(), cookies)
                    .await?;
                Ok(QrPollState::Confirmed(session))
            }
            _ => Err(CoreError::Api {
                code: data_code,
                message: data_message,
            }),
        }
    }

    pub async fn import_cookie(&self, raw_header: &str) -> Result<AccountCookieSession, CoreError> {
        let cookies = parse_login_cookie_header(raw_header)?;
        let nav = self.fetch_nav_with_cookies(&cookies).await?;
        let (code, message) = response_code_and_message(&nav);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let is_login = nav
            .pointer("/data/isLogin")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !is_login {
            return Err(CoreError::Auth("cookie is not logged in".to_string()));
        }

        let mid = nav.pointer("/data/mid").map_or(0, json_u64);
        if mid == 0 {
            return Err(CoreError::Auth("nav response missing valid mid".to_string()));
        }
        let uname = nav
            .pointer("/data/uname")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let face = nav
            .pointer("/data/face")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let sess_data = cookies.get("SESSDATA").cloned().unwrap_or_default();
        let bili_jct = cookies.get("bili_jct").cloned().unwrap_or_default();
        let dede_user_id = cookies
            .get("DedeUserID")
            .cloned()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| mid.to_string());

        let session = AccountCookieSession {
            storage_key: storage_key_for_sessdata(&sess_data),
            mid,
            uname,
            face,
            sess_data,
            bili_jct,
            dede_user_id,
            access_token: None,
            refresh_token: None,
            access_token_platform: None,
            web_refresh_token: None,
            updated_at_ms: now_ms(),
        };

        self.http
            .sessions()
            .upsert_and_activate(session.clone(), cookies)
            .await?;
        Ok(session)
    }

    pub async fn refresh_tv_token(&self) -> Result<Option<AccountCookieSession>, CoreError> {
        let _guard = self.refresh_lock.lock().await;

        let identity = self.http.sessions().current_identity().await;
        let Some(active) = self.http.sessions().active_session().await else {
            return Ok(None);
        };
        if active.access_token_platform != Some(AccessTokenPlatform::Tv) {
            return Ok(None);
        }

        let (Some(access_token), Some(refresh_token)) = (
            active
                .access_token
                .as_deref()
                .filter(|v| !v.is_empty()),
            active
                .refresh_token
                .as_deref()
                .filter(|v| !v.is_empty()),
        ) else {
            return Ok(None);
        };

        let mut params = BTreeMap::new();
        params.insert("access_token".to_string(), access_token.to_string());
        params.insert("refresh_token".to_string(), refresh_token.to_string());
        params.insert("ts".to_string(), now_sec().to_string());
        let signed = sign_encoded(params, AppCredential::TV);
        let form: Vec<(String, String)> = signed.into_iter().collect();

        let url = format!(
            "{}/api/v2/oauth2/refresh_token",
            self.http.config().passport_base
        );
        let (json, _) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        // Abort if the active account switched or logged out while refresh was in flight.
        if !self.http.sessions().is_current_identity(identity).await {
            return Ok(None);
        }

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let new_access = non_empty_str(json.pointer("/data/token_info/access_token"))
            .ok_or_else(|| CoreError::Auth("token refresh missing access_token".to_string()))?;
        let new_refresh = non_empty_str(json.pointer("/data/token_info/refresh_token"))
            .unwrap_or_else(|| refresh_token.to_string());

        let rotated_cookies = extract_cookie_info_array(&json);
        let mut updated = active.clone();
        updated.access_token = Some(new_access);
        updated.refresh_token = Some(new_refresh);
        updated.access_token_platform = Some(AccessTokenPlatform::Tv);
        updated.updated_at_ms = now_ms();

        let next_cookies = if rotated_cookies.is_empty() {
            None
        } else {
            let mut merged = self
                .http
                .sessions()
                .account_cookie_jar(&active.storage_key)
                .await
                .unwrap_or_else(|| active.seed_cookie_map());
            for (k, v) in rotated_cookies {
                merged.insert(k, v);
            }
            if let Some(sess) = merged.get("SESSDATA") {
                updated.sess_data = sess.clone();
            }
            if let Some(jct) = merged.get("bili_jct") {
                updated.bili_jct = jct.clone();
            }
            if let Some(uid) = merged.get("DedeUserID") {
                updated.dede_user_id = uid.clone();
            }
            Some(merged)
        };

        let applied = self
            .http
            .sessions()
            .update_session_if_current(identity, updated.clone(), next_cookies)
            .await?;
        if !applied {
            return Ok(None);
        }

        Ok(Some(updated))
    }

    pub async fn sync_current_account_session(
        &self,
    ) -> Result<Option<AccountCookieSession>, CoreError> {
        let identity = self.http.sessions().current_identity().await;
        let Some(active) = self.http.sessions().active_session().await else {
            return Ok(None);
        };
        let cookies = self
            .http
            .sessions()
            .account_cookie_jar(&active.storage_key)
            .await
            .unwrap_or_else(|| active.seed_cookie_map());

        let nav = self.fetch_nav_with_cookies(&cookies).await?;
        // Drop stale sync results if generation changed while the request was in flight.
        if !self.http.sessions().is_current_identity(identity).await {
            return Ok(None);
        }

        let (code, message) = response_code_and_message(&nav);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }
        let is_login = nav
            .pointer("/data/isLogin")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !is_login {
            return Err(CoreError::Auth("active session is no longer logged in".to_string()));
        }

        let mut updated = active;
        let mid = nav.pointer("/data/mid").map_or(0, json_u64);
        if mid > 0 {
            updated.mid = mid;
        }
        if let Some(uname) = nav.pointer("/data/uname").and_then(Value::as_str) {
            updated.uname = uname.to_string();
        }
        if let Some(face) = nav.pointer("/data/face").and_then(Value::as_str) {
            updated.face = face.to_string();
        }
        updated.updated_at_ms = now_ms();

        let applied = self
            .http
            .sessions()
            .update_session_if_current(identity, updated.clone(), None)
            .await?;
        if !applied {
            return Ok(None);
        }

        Ok(Some(updated))
    }

    async fn fetch_nav_with_cookies(&self, cookies: &CookieMap) -> Result<Value, CoreError> {
        let url = format!("{}/x/web-interface/nav", self.http.config().api_base);
        let resp = self
            .http
            .execute_with_explicit_cookie(
                Method::GET,
                &url,
                cookies,
                None,
                RequestHeaderProfile::WebApi,
            )
            .await?
            .error_for_status()?;
        let bytes = resp.bytes().await?;
        serde_json::from_slice(&bytes).map_err(CoreError::from)
    }

    async fn fetch_nav_profile_best_effort(
        &self,
        cookies: &CookieMap,
    ) -> Option<(u64, String, String)> {
        let nav = self.fetch_nav_with_cookies(cookies).await.ok()?;
        let (code, _) = response_code_and_message(&nav);
        if code != 0 {
            return None;
        }
        let mid = nav.pointer("/data/mid").map_or(0, json_u64);
        let uname = nav
            .pointer("/data/uname")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let face = nav
            .pointer("/data/face")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        Some((mid, uname, face))
    }
}

fn extract_cookie_info_array(json: &Value) -> CookieMap {
    let mut cookies = CookieMap::new();
    let Some(items) = json
        .pointer("/data/cookie_info/cookies")
        .and_then(Value::as_array)
    else {
        return cookies;
    };
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(value) = item.get("value").and_then(Value::as_str) else {
            continue;
        };
        if !name.is_empty() && !value.is_empty() {
            cookies.insert(name.to_string(), value.to_string());
        }
    }
    cookies
}

fn response_code_and_message(json: &Value) -> (i64, String) {
    let code = json.get("code").and_then(Value::as_i64).unwrap_or(-1);
    let message = json
        .get("message")
        .or_else(|| json.get("msg"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    (code, message)
}

fn json_u64(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_i64().and_then(|n| u64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0)
}

fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}
