// Ported from jay3-yy/BiliPai (SessionRepository.kt, LoginViewModel.kt, TokenRefreshHelper.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;
use url::Url;

use crate::auth::app_sign::{sign_encoded, AppCredential};
use crate::auth::cookie_import::parse_login_cookie_header;
use crate::auth::phone_region::{parse_country_list, PhoneRegion};
use crate::auth::rsa_pkcs1::RsaPublicKey;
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

/// Which device a scanned QR code belongs to for official TV-scan authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfficialQrTarget {
    Web,
    Tv,
}

/// Result of authorizing another device's scanned QR code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialQrAuthorizationResult {
    pub confirmed: bool,
    pub target: OfficialQrTarget,
    pub message: String,
}

/// The six user-facing login methods exposed by Lan (BiliPai Option B parity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoginMethod {
    AndroidHdQr,
    WebQr,
    OfficialTvScan,
    Sms,
    Password,
    CookieImport,
    BiliPaiTransfer,
}

impl LoginMethod {
    pub const ALL: [LoginMethod; 7] = [
        Self::AndroidHdQr,
        Self::WebQr,
        Self::OfficialTvScan,
        Self::Sms,
        Self::Password,
        Self::CookieImport,
        Self::BiliPaiTransfer,
    ];
}

/// A Geetest/CAPTCHA challenge handed visibly to the user. Lan never solves or
/// bypasses CAPTCHA; the UI renders the challenge and returns the user's tokens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptchaChallenge {
    pub token: String,
    pub gt: String,
    pub challenge: String,
    pub key_type: String,
    pub user_verify_url: String,
}

/// The tokens the user's own CAPTCHA interaction produced in the visible UI.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserCaptchaCompletion {
    pub validate: String,
    pub seccode: String,
    pub challenge: String,
}

/// Outcome of an SMS login attempt.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmsLoginOutcome {
    Success(AccountCookieSession),
    NeedCaptcha(CaptchaChallenge),
}

/// RSA public key + hash salt fetched from `x/passport-login/web/key`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordRsaKey {
    pub hash: String,
    pub public_key_pem: String,
}

/// Safe-center (`status = 2`) risk challenge requiring SMS verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeCenterRiskChallenge {
    pub tmp_token: String,
    pub request_id: String,
    pub source: String,
    pub user_verify_url: String,
}

/// Account info shown during safe-center verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeCenterInfo {
    pub account: String,
    pub country_code: String,
    pub tel: String,
}

/// Outcome of a password login attempt.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordLoginOutcome {
    Success(AccountCookieSession),
    NeedCaptcha(CaptchaChallenge),
    NeedSafeCenterRisk(SafeCenterRiskChallenge),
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
        self.poll_tv_style_qr(auth_code, AppCredential::TV, AccessTokenPlatform::Tv)
            .await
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

impl AuthService {
    fn android_hd_base_params() -> BTreeMap<String, String> {
        let mut params = BTreeMap::new();
        params.insert("mobi_app".to_string(), "android_hd".to_string());
        params.insert("platform".to_string(), "android".to_string());
        params.insert("local_id".to_string(), "0".to_string());
        params.insert("ts".to_string(), now_sec().to_string());
        params
    }

    async fn finalize_cookie_login_with_mid(
        &self,
        cookies: CookieMap,
        mid_hint: u64,
        access_token: Option<String>,
        refresh_token: Option<String>,
        platform: Option<AccessTokenPlatform>,
        web_refresh_token: Option<String>,
    ) -> Result<AccountCookieSession, CoreError> {
        let sess_data = cookies
            .get("SESSDATA")
            .cloned()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| CoreError::Auth("login response missing SESSDATA".to_string()))?;
        let bili_jct = cookies.get("bili_jct").cloned().unwrap_or_default();

        let (nav_mid, uname, face) = self
            .fetch_nav_profile_best_effort(&cookies)
            .await
            .unwrap_or((0, String::new(), String::new()));

        let mut mid = mid_hint;
        if mid == 0 {
            mid = cookies
                .get("DedeUserID")
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
        }
        if mid == 0 {
            mid = nav_mid;
        }

        let dede_user_id = cookies
            .get("DedeUserID")
            .cloned()
            .filter(|value| !value.is_empty())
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
            access_token_platform: platform,
            web_refresh_token,
            updated_at_ms: now_ms(),
        };

        self.http
            .sessions()
            .upsert_and_activate(session.clone(), cookies)
            .await?;
        Ok(session)
    }

    async fn poll_tv_style_qr(
        &self,
        auth_code: &str,
        cred: AppCredential,
        platform: AccessTokenPlatform,
    ) -> Result<QrPollState, CoreError> {
        let mut params = BTreeMap::new();
        params.insert("auth_code".to_string(), auth_code.to_string());
        params.insert("local_id".to_string(), "0".to_string());
        params.insert("ts".to_string(), now_sec().to_string());
        let signed = sign_encoded(params, cred);
        let form: Vec<(String, String)> = signed.into_iter().collect();

        let url = format!(
            "{}/x/passport-tv-login/qrcode/poll",
            self.http.config().passport_base
        );
        let (json, set_cookies) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        match code {
            86039 => Ok(QrPollState::Waiting),
            86090 => Ok(QrPollState::ScannedUnconfirmed),
            86038 => Ok(QrPollState::Expired),
            0 => {
                let mut cookies = extract_cookie_info_array(&json);
                merge_cookie_updates(&mut cookies, &set_cookies);
                let (mid, access_token, refresh_token) = extract_login_identity(&json);
                let session = self
                    .finalize_cookie_login_with_mid(
                        cookies,
                        mid,
                        access_token,
                        refresh_token,
                        Some(platform),
                        None,
                    )
                    .await?;
                Ok(QrPollState::Confirmed(session))
            }
            _ => Err(CoreError::Api { code, message }),
        }
    }

    /// Method 1: Android-HD signed QR login (the new default; 4K/HDR capable token).
    pub async fn request_android_hd_qr(&self) -> Result<QrCodeChallenge, CoreError> {
        let params = Self::android_hd_base_params();
        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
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

        let qr_url = non_empty_str(json.pointer("/data/url")).ok_or_else(|| {
            CoreError::Auth("Android HD QR response missing data.url".to_string())
        })?;
        let auth_code = non_empty_str(json.pointer("/data/auth_code")).ok_or_else(|| {
            CoreError::Auth("Android HD QR response missing data.auth_code".to_string())
        })?;
        Ok(QrCodeChallenge {
            url: qr_url,
            token: auth_code,
        })
    }

    /// Method 1: polls an Android-HD QR code, issuing an Android-HD token session.
    pub async fn poll_android_hd_qr(&self, auth_code: &str) -> Result<QrPollState, CoreError> {
        self.poll_tv_style_qr(auth_code, AppCredential::ANDROID_HD, AccessTokenPlatform::AndroidHd)
            .await
    }

    /// Method 2: authorizes another device's scanned QR using the current access_key.
    pub async fn authorize_official_qr(
        &self,
        qr_url: &str,
    ) -> Result<OfficialQrAuthorizationResult, CoreError> {
        let active = self.http.sessions().active_session().await.ok_or_else(|| {
            CoreError::Auth("official QR authorization requires an active session".to_string())
        })?;
        let access_key = active
            .access_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                CoreError::Auth("official QR authorization requires an access_token".to_string())
            })?
            .to_string();
        let cred = match active.access_token_platform {
            Some(AccessTokenPlatform::Tv) => AppCredential::TV,
            _ => AppCredential::ANDROID_HD,
        };

        let parsed = Url::parse(qr_url).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
        let mut query: BTreeMap<String, String> = BTreeMap::new();
        for (key, value) in parsed.query_pairs() {
            query.insert(key.into_owned(), value.into_owned());
        }

        let is_tv = qr_url.contains("passport-tv-login");
        let target = if is_tv {
            OfficialQrTarget::Tv
        } else {
            OfficialQrTarget::Web
        };

        let mut params = BTreeMap::new();
        params.insert("access_key".to_string(), access_key);
        if is_tv {
            params.insert(
                "auth_code".to_string(),
                query.get("auth_code").cloned().unwrap_or_default(),
            );
            params.insert("scanning_type".to_string(), "1".to_string());
        } else {
            params.insert(
                "qrcode_key".to_string(),
                query
                    .get("qrcode_key")
                    .or_else(|| query.get("key"))
                    .cloned()
                    .unwrap_or_default(),
            );
        }

        let signed = sign_encoded(params, cred);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let path = if is_tv {
            "x/passport-tv-login/h5/qrcode/confirm"
        } else {
            "x/passport-login/web/qrcode/confirm"
        };
        let url = format!("{}/{}", self.http.config().passport_base, path);
        let (json, _) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }
        Ok(OfficialQrAuthorizationResult {
            confirmed: true,
            target,
            message,
        })
    }

    /// Method 3: fetches the SMS phone region list.
    pub async fn fetch_phone_regions(&self) -> Result<Vec<PhoneRegion>, CoreError> {
        let url = format!(
            "{}/web/generic/country/list",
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
        Ok(parse_country_list(&json))
    }

    /// Method 3: fetches a Geetest CAPTCHA challenge for the SMS flow.
    pub async fn request_captcha_challenge(&self) -> Result<CaptchaChallenge, CoreError> {
        let url = format!(
            "{}/x/passport-login/captcha?source=main_web",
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
        Ok(captcha_challenge_from_json(&json))
    }

    /// Method 3: sends the SMS verification code using the user-completed CAPTCHA.
    pub async fn send_sms_code(
        &self,
        cid: i64,
        tel: &str,
        captcha: &UserCaptchaCompletion,
    ) -> Result<(), CoreError> {
        let mut params = Self::android_hd_base_params();
        params.insert("cid".to_string(), cid.to_string());
        params.insert("tel".to_string(), tel.to_string());
        if !captcha.validate.is_empty() {
            params.insert("gee_validate".to_string(), captcha.validate.clone());
        }
        if !captcha.seccode.is_empty() {
            params.insert("gee_seccode".to_string(), captcha.seccode.clone());
        }
        if !captcha.challenge.is_empty() {
            params.insert("gee_challenge".to_string(), captcha.challenge.clone());
        }

        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/passport-login/sms/send",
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
        Ok(())
    }

    /// Method 3: logs in with the received SMS code, surfacing `-105` as a re-challenge.
    pub async fn login_with_sms(
        &self,
        cid: i64,
        tel: &str,
        code_str: &str,
    ) -> Result<SmsLoginOutcome, CoreError> {
        let mut params = Self::android_hd_base_params();
        params.insert("cid".to_string(), cid.to_string());
        params.insert("tel".to_string(), tel.to_string());
        params.insert("code".to_string(), code_str.to_string());
        params.insert(
            "from_pv".to_string(),
            "main.homepage.avatar-nologin.all.click".to_string(),
        );
        params.insert("from_url".to_string(), "https://www.bilibili.com/".to_string());
        if let Ok(key) = self.fetch_password_rsa_key().await {
            if let Ok(device_token) = encrypt_device_token(&key, now_sec()) {
                params.insert("device_token".to_string(), device_token);
            }
        }

        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/passport-login/login/sms",
            self.http.config().passport_base
        );
        let (json, set_cookies) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        match code {
            0 => {
                let mut cookies = extract_cookie_info_array(&json);
                merge_cookie_updates(&mut cookies, &set_cookies);
                let (mid, access_token, refresh_token) = extract_login_identity(&json);
                let session = self
                    .finalize_cookie_login_with_mid(
                        cookies,
                        mid,
                        access_token,
                        refresh_token,
                        None,
                        None,
                    )
                    .await?;
                Ok(SmsLoginOutcome::Success(session))
            }
            -105 => {
                let recaptcha_url = non_empty_str(json.pointer("/data/url"))
                    .or_else(|| non_empty_str(json.pointer("/data/recaptcha_url")))
                    .unwrap_or_default();
                let token = non_empty_str(json.pointer("/data/token")).unwrap_or_default();
                Ok(SmsLoginOutcome::NeedCaptcha(captcha_challenge_from_url(
                    &recaptcha_url,
                    &token,
                )))
            }
            _ => Err(CoreError::Api { code, message }),
        }
    }

    /// Method 4: fetches the password-login RSA public key and hash salt.
    pub async fn fetch_password_rsa_key(&self) -> Result<PasswordRsaKey, CoreError> {
        let url = format!(
            "{}/x/passport-login/web/key",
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
        let hash = non_empty_str(json.pointer("/data/hash")).ok_or_else(|| {
            CoreError::Auth("password RSA key response missing data.hash".to_string())
        })?;
        let public_key_pem = non_empty_str(json.pointer("/data/key")).ok_or_else(|| {
            CoreError::Auth("password RSA key response missing data.key".to_string())
        })?;
        Ok(PasswordRsaKey {
            hash,
            public_key_pem,
        })
    }

    /// Method 4: password login, surfacing CAPTCHA and safe-center risk challenges.
    pub async fn login_with_password(
        &self,
        username: &str,
        password: &str,
    ) -> Result<PasswordLoginOutcome, CoreError> {
        let key = self.fetch_password_rsa_key().await?;
        let rsa = RsaPublicKey::from_pem_spki(&key.public_key_pem)?;
        let plaintext = format!("{}{}", key.hash, password);
        let encrypted_password = base64::engine::general_purpose::STANDARD
            .encode(rsa.encrypt(plaintext.as_bytes())?);

        let mut params = Self::android_hd_base_params();
        params.insert("username".to_string(), username.to_string());
        params.insert("password".to_string(), encrypted_password);
        params.insert("permission".to_string(), "ALL".to_string());
        params.insert(
            "from_pv".to_string(),
            "main.homepage.avatar-nologin.all.click".to_string(),
        );
        params.insert("from_url".to_string(), "https://www.bilibili.com/".to_string());
        if let Ok(device_token) = encrypt_device_token(&key, now_sec()) {
            params.insert("device_token".to_string(), device_token);
        }

        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/passport-login/oauth2/login",
            self.http.config().passport_base
        );
        let (json, set_cookies) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;

        let (code, message) = response_code_and_message(&json);
        if code == -105 {
            let recaptcha_url = non_empty_str(json.pointer("/data/url"))
                .or_else(|| non_empty_str(json.pointer("/data/recaptcha_url")))
                .unwrap_or_default();
            let token = non_empty_str(json.pointer("/data/token")).unwrap_or_default();
            return Ok(PasswordLoginOutcome::NeedCaptcha(captcha_challenge_from_url(
                &recaptcha_url,
                &token,
            )));
        }
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }

        let status = json.pointer("/data/status").and_then(Value::as_i64).unwrap_or(0);
        let risk_url = non_empty_str(json.pointer("/data/url"));
        if status == 2 {
            return Ok(PasswordLoginOutcome::NeedSafeCenterRisk(
                safe_center_challenge_from_url(risk_url.as_deref().unwrap_or("")),
            ));
        }

        let mut cookies = extract_cookie_info_array(&json);
        merge_cookie_updates(&mut cookies, &set_cookies);
        if !cookies.contains_key("SESSDATA") {
            if let Some(url) = risk_url.as_deref() {
                merge_redirect_cookies(&mut cookies, url);
            }
        }
        let (mid, access_token, refresh_token) = extract_login_identity(&json);
        let web_refresh_token = non_empty_str(json.pointer("/data/refresh_token"));
        let session = self
            .finalize_cookie_login_with_mid(
                cookies,
                mid,
                access_token,
                refresh_token,
                None,
                web_refresh_token,
            )
            .await?;
        Ok(PasswordLoginOutcome::Success(session))
    }

    /// Method 4: fetches safe-center account info for a `status = 2` risk challenge.
    pub async fn fetch_safecenter_info(
        &self,
        challenge: &SafeCenterRiskChallenge,
    ) -> Result<SafeCenterInfo, CoreError> {
        let url = format!(
            "{}/x/safecenter/user/info?tmp_token={}&request_id={}&source={}",
            self.http.config().passport_base,
            encode_rfc3986(&challenge.tmp_token),
            encode_rfc3986(&challenge.request_id),
            encode_rfc3986(&challenge.source)
        );
        let (json, _) = self
            .http
            .execute_anonymous_get(&url, RequestHeaderProfile::WebApi)
            .await?;
        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }
        Ok(SafeCenterInfo {
            account: non_empty_str(json.pointer("/data/account"))
                .or_else(|| non_empty_str(json.pointer("/data/mid")))
                .unwrap_or_default(),
            country_code: non_empty_str(json.pointer("/data/country_code"))
                .or_else(|| non_empty_str(json.pointer("/data/countryCode")))
                .unwrap_or_default(),
            tel: non_empty_str(json.pointer("/data/tel"))
                .or_else(|| non_empty_str(json.pointer("/data/phone")))
                .unwrap_or_default(),
        })
    }

    /// Method 4: sends the safe-center risk-verification SMS.
    pub async fn send_safecenter_sms(
        &self,
        challenge: &SafeCenterRiskChallenge,
    ) -> Result<(), CoreError> {
        let mut params = BTreeMap::new();
        params.insert("tmp_token".to_string(), challenge.tmp_token.clone());
        params.insert("request_id".to_string(), challenge.request_id.clone());
        params.insert("source".to_string(), challenge.source.clone());
        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/safecenter/common/sms/send",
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
        Ok(())
    }

    /// Method 4: verifies the safe-center SMS code, returning the exchange token.
    pub async fn verify_safecenter_sms(
        &self,
        challenge: &SafeCenterRiskChallenge,
        code: &str,
    ) -> Result<String, CoreError> {
        let mut params = BTreeMap::new();
        params.insert("tmp_token".to_string(), challenge.tmp_token.clone());
        params.insert("request_id".to_string(), challenge.request_id.clone());
        params.insert("source".to_string(), challenge.source.clone());
        params.insert("code".to_string(), code.to_string());
        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/safecenter/login/tel/verify",
            self.http.config().passport_base
        );
        let (json, _) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;
        let (code_num, message) = response_code_and_message(&json);
        if code_num != 0 {
            return Err(CoreError::Api {
                code: code_num,
                message,
            });
        }
        let token = non_empty_str(json.pointer("/data/token"))
            .or_else(|| non_empty_str(json.pointer("/data/verify_token")))
            .unwrap_or_else(|| challenge.tmp_token.clone());
        Ok(token)
    }

    /// Method 4: exchanges a safe-center verification token for a live session.
    pub async fn exchange_safecenter_token(
        &self,
        verify_token: &str,
    ) -> Result<AccountCookieSession, CoreError> {
        let mut params = Self::android_hd_base_params();
        params.insert("grant_type".to_string(), "authorization_code".to_string());
        params.insert("code".to_string(), verify_token.to_string());
        let signed = sign_encoded(params, AppCredential::ANDROID_HD);
        let form: Vec<(String, String)> = signed.into_iter().collect();
        let url = format!(
            "{}/x/passport-login/oauth2/access_token",
            self.http.config().passport_base
        );
        let (json, set_cookies) = self
            .http
            .execute_anonymous_form(&url, form, RequestHeaderProfile::WebApi)
            .await?;
        let (code, message) = response_code_and_message(&json);
        if code != 0 {
            return Err(CoreError::Api { code, message });
        }
        let mut cookies = extract_cookie_info_array(&json);
        merge_cookie_updates(&mut cookies, &set_cookies);
        let (mid, access_token, refresh_token) = extract_login_identity(&json);
        self.finalize_cookie_login_with_mid(cookies, mid, access_token, refresh_token, None, None)
            .await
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

fn extract_login_identity(json: &Value) -> (u64, Option<String>, Option<String>) {
    let mid = json
        .pointer("/data/token_info/mid")
        .map_or_else(|| json.pointer("/data/mid").map_or(0, json_u64), json_u64);
    let access_token = non_empty_str(json.pointer("/data/token_info/access_token"))
        .or_else(|| non_empty_str(json.pointer("/data/access_token")));
    let refresh_token = non_empty_str(json.pointer("/data/token_info/refresh_token"))
        .or_else(|| non_empty_str(json.pointer("/data/refresh_token")));
    (mid, access_token, refresh_token)
}

fn merge_redirect_cookies(cookies: &mut CookieMap, url: &str) {
    let Ok(parsed) = Url::parse(url) else {
        return;
    };
    for (key, value) in parsed.query_pairs() {
        if matches!(key.as_ref(), "SESSDATA" | "bili_jct" | "DedeUserID") && !value.is_empty() {
            cookies
                .entry(key.into_owned())
                .or_insert_with(|| value.into_owned());
        }
    }
}

fn geetest_verify_url(gt: &str, challenge: &str) -> String {
    if gt.is_empty() {
        String::new()
    } else {
        format!("https://www.geetest.com/challenge?gt={gt}&challenge={challenge}")
    }
}

fn captcha_challenge_from_json(json: &Value) -> CaptchaChallenge {
    let token = non_empty_str(json.pointer("/data/token")).unwrap_or_default();
    let key_type = non_empty_str(json.pointer("/data/type")).unwrap_or_else(|| "geetest".to_string());
    let gt = non_empty_str(json.pointer("/data/geetest/gt"))
        .or_else(|| non_empty_str(json.pointer("/data/gt")))
        .unwrap_or_default();
    let challenge = non_empty_str(json.pointer("/data/geetest/challenge"))
        .or_else(|| non_empty_str(json.pointer("/data/challenge")))
        .unwrap_or_default();
    let user_verify_url = non_empty_str(json.pointer("/data/geetest/url"))
        .or_else(|| non_empty_str(json.pointer("/data/url")))
        .unwrap_or_else(|| geetest_verify_url(&gt, &challenge));
    CaptchaChallenge {
        token,
        gt,
        challenge,
        key_type,
        user_verify_url,
    }
}

fn captcha_challenge_from_url(url: &str, token: &str) -> CaptchaChallenge {
    let mut gt = String::new();
    let mut challenge = String::new();
    if let Ok(parsed) = Url::parse(url) {
        for (key, value) in parsed.query_pairs() {
            match key.as_ref() {
                "gt" => gt = value.into_owned(),
                "challenge" => challenge = value.into_owned(),
                _ => {}
            }
        }
    }
    CaptchaChallenge {
        token: token.to_string(),
        gt,
        challenge,
        key_type: "geetest".to_string(),
        user_verify_url: url.to_string(),
    }
}

fn safe_center_challenge_from_url(url: &str) -> SafeCenterRiskChallenge {
    let mut tmp_token = String::new();
    let mut request_id = String::new();
    let mut source = String::new();
    if let Ok(parsed) = Url::parse(url) {
        for (key, value) in parsed.query_pairs() {
            match key.as_ref() {
                "tmp_token" => tmp_token = value.into_owned(),
                "request_id" => request_id = value.into_owned(),
                "source" => source = value.into_owned(),
                _ => {}
            }
        }
    }
    SafeCenterRiskChallenge {
        tmp_token,
        request_id,
        source,
        user_verify_url: url.to_string(),
    }
}

fn encrypt_device_token(key: &PasswordRsaKey, seed: u64) -> Result<String, CoreError> {
    let raw = format!(
        "{:016x}",
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17)
    );
    let token: String = raw.chars().take(16).collect();
    let rsa = RsaPublicKey::from_pem_spki(&key.public_key_pem)?;
    let cipher = rsa.encrypt(token.as_bytes())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(cipher))
}

