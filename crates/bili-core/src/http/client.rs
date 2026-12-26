// Ported from jay3-yy/BiliPai (BilibiliRequestHeaderPolicy.kt, ApiClient.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, COOKIE, LOCATION, ORIGIN, REFERER, SET_COOKIE, USER_AGENT};
use reqwest::{redirect, Method, RequestBuilder, Response, StatusCode};
use serde_json::Value;
use url::Url;

use crate::auth::wbi::WbiKeyManager;
use crate::error::CoreError;
use crate::http::headers::{
    build_cookie_header, compute_aurora_eid, generate_buvid3, is_bilibili_domain,
    rewrite_watch_history_form, RequestHeaderProfile, APP_KEY_ANDROID64, AURORA_ZONE_SH001,
    BILIBILI_ORIGIN, BILIBILI_REFERER, DART_PLAYURL_UA, DEFAULT_WEB_UA, LIVE_ORIGIN, LIVE_REFERER,
};
use crate::session::{AccountPurpose, CookieMap, FrozenSession, SessionManager};

const DEFAULT_API_BASE: &str = "https://api.bilibili.com";
const DEFAULT_LIVE_BASE: &str = "https://api.live.bilibili.com";
const DEFAULT_PASSPORT_BASE: &str = "https://passport.bilibili.com";
const DEFAULT_SEARCH_SUGGEST_BASE: &str = "https://s.search.bilibili.com";
const MAX_REDIRECTS: usize = 5;

#[derive(Clone, Debug)]
pub struct BiliHttpClientConfig {
    pub api_base: String,
    pub live_base: String,
    pub passport_base: String,
    pub search_suggest_base: String,
}

impl Default for BiliHttpClientConfig {
    fn default() -> Self {
        Self {
            api_base: DEFAULT_API_BASE.to_string(),
            live_base: DEFAULT_LIVE_BASE.to_string(),
            passport_base: DEFAULT_PASSPORT_BASE.to_string(),
            search_suggest_base: DEFAULT_SEARCH_SUGGEST_BASE.to_string(),
        }
    }
}

impl BiliHttpClientConfig {
    pub fn with_bases(
        api_base: impl Into<String>,
        live_base: impl Into<String>,
        passport_base: impl Into<String>,
        search_suggest_base: impl Into<String>,
    ) -> Self {
        Self {
            api_base: api_base.into().trim_end_matches('/').to_string(),
            live_base: live_base.into().trim_end_matches('/').to_string(),
            passport_base: passport_base.into().trim_end_matches('/').to_string(),
            search_suggest_base: search_suggest_base.into().trim_end_matches('/').to_string(),
        }
    }
}

type OriginKey = (String, String, Option<u16>);

struct BiliHttpClientInner {
    client: reqwest::Client,
    sessions: SessionManager,
    config: BiliHttpClientConfig,
    trusted_origins: Vec<OriginKey>,
    wbi: WbiKeyManager,
}

#[derive(Clone)]
pub struct BiliHttpClient {
    inner: Arc<BiliHttpClientInner>,
}

impl BiliHttpClient {
    pub fn new(sessions: SessionManager) -> Result<Self, CoreError> {
        Self::new_with_config(sessions, BiliHttpClientConfig::default())
    }

    pub fn new_with_config(
        sessions: SessionManager,
        mut config: BiliHttpClientConfig,
    ) -> Result<Self, CoreError> {
        config.api_base = config.api_base.trim_end_matches('/').to_string();
        config.live_base = config.live_base.trim_end_matches('/').to_string();
        config.passport_base = config.passport_base.trim_end_matches('/').to_string();
        config.search_suggest_base = config.search_suggest_base.trim_end_matches('/').to_string();

        // Disable automatic redirects and global cookie jar so every hop strictly recomputes domain-scoped headers.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(redirect::Policy::none())
            .user_agent(DEFAULT_WEB_UA)
            .build()?;

        let mut trusted_origins = Vec::new();
        for base in [
            &config.api_base,
            &config.live_base,
            &config.passport_base,
            &config.search_suggest_base,
        ] {
            if let Some(origin) = Url::parse(base).ok().and_then(|parsed| origin_key(&parsed)) {
                if !trusted_origins.contains(&origin) {
                    trusted_origins.push(origin);
                }
            }
        }

        let wbi = WbiKeyManager::new(config.api_base.clone(), client.clone());

        Ok(Self {
            inner: Arc::new(BiliHttpClientInner {
                client,
                sessions,
                config,
                trusted_origins,
                wbi,
            }),
        })
    }

    pub fn sessions(&self) -> &SessionManager {
        &self.inner.sessions
    }

    pub fn config(&self) -> &BiliHttpClientConfig {
        &self.inner.config
    }

    pub fn wbi(&self) -> &WbiKeyManager {
        &self.inner.wbi
    }

    pub fn reqwest_client(&self) -> &reqwest::Client {
        &self.inner.client
    }

    pub fn is_trusted_url(&self, url: &Url) -> bool {
        if url.host_str().is_some_and(is_bilibili_domain) {
            return true;
        }
        origin_key(url).is_some_and(|key| self.inner.trusted_origins.contains(&key))
    }

    pub async fn send_for_purpose(
        &self,
        method: Method,
        url: &str,
        purpose: AccountPurpose,
        profile: RequestHeaderProfile,
        mut form: Option<Vec<(String, String)>>,
        is_watch_history: bool,
    ) -> Result<(Response, FrozenSession), CoreError> {
        let frozen = self.inner.sessions.freeze_session_for(purpose).await;
        if let Some(form_vec) = form.as_mut().filter(|_| is_watch_history) {
            rewrite_watch_history_form(form_vec, &frozen.cookies, frozen.mid.unwrap_or(0));
        }

        let resp = self
            .send_with_redirects(
                method,
                url,
                Some(&frozen.cookies),
                frozen.mid,
                profile,
                form,
                Some(&frozen),
            )
            .await?;
        Ok((resp, frozen))
    }

    pub async fn get_json_for_purpose(
        &self,
        url: &str,
        purpose: AccountPurpose,
        profile: RequestHeaderProfile,
    ) -> Result<(Value, FrozenSession), CoreError> {
        let (resp, frozen) = self
            .send_for_purpose(Method::GET, url, purpose, profile, None, false)
            .await?;
        let resp = resp.error_for_status()?;
        let bytes = resp.bytes().await?;
        let json = serde_json::from_slice(&bytes)?;
        Ok((json, frozen))
    }

    pub async fn post_form_for_purpose(
        &self,
        url: &str,
        purpose: AccountPurpose,
        profile: RequestHeaderProfile,
        form: Vec<(String, String)>,
        is_watch_history: bool,
    ) -> Result<(Value, FrozenSession), CoreError> {
        let (resp, frozen) = self
            .send_for_purpose(
                Method::POST,
                url,
                purpose,
                profile,
                Some(form),
                is_watch_history,
            )
            .await?;
        let resp = resp.error_for_status()?;
        let bytes = resp.bytes().await?;
        let json = serde_json::from_slice(&bytes)?;
        Ok((json, frozen))
    }

    pub async fn execute_with_explicit_cookie(
        &self,
        method: Method,
        url: &str,
        explicit_cookies: &CookieMap,
        mid: Option<u64>,
        profile: RequestHeaderProfile,
    ) -> Result<Response, CoreError> {
        // Explicit cookie requests never mutate the active session or persist Set-Cookie headers.
        self.send_with_redirects(
            method,
            url,
            Some(explicit_cookies),
            mid,
            profile,
            None,
            None,
        )
        .await
    }

    pub async fn execute_anonymous_form(
        &self,
        url: &str,
        form: Vec<(String, String)>,
        profile: RequestHeaderProfile,
    ) -> Result<(Value, Vec<String>), CoreError> {
        let resp = self
            .send_with_redirects(Method::POST, url, None, None, profile, Some(form), None)
            .await?
            .error_for_status()?;
        let set_cookies = extract_set_cookies(resp.headers());
        let bytes = resp.bytes().await?;
        let json = serde_json::from_slice(&bytes)?;
        Ok((json, set_cookies))
    }

    pub async fn execute_anonymous_get(
        &self,
        url: &str,
        profile: RequestHeaderProfile,
    ) -> Result<(Value, Vec<String>), CoreError> {
        let resp = self
            .send_with_redirects(Method::GET, url, None, None, profile, None, None)
            .await?
            .error_for_status()?;
        let set_cookies = extract_set_cookies(resp.headers());
        let bytes = resp.bytes().await?;
        let json = serde_json::from_slice(&bytes)?;
        Ok((json, set_cookies))
    }

    pub async fn guest_get(
        &self,
        url: &str,
        profile: RequestHeaderProfile,
    ) -> Result<Response, CoreError> {
        let mut ephemeral = CookieMap::new();
        ephemeral.insert("buvid3".to_string(), generate_buvid3());
        self.execute_with_explicit_cookie(Method::GET, url, &ephemeral, None, profile)
            .await
    }

    pub async fn guest_get_json(
        &self,
        url: &str,
        profile: RequestHeaderProfile,
    ) -> Result<Value, CoreError> {
        let resp = self.guest_get(url, profile).await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        serde_json::from_slice(&bytes).map_err(CoreError::from)
    }

    pub async fn activate_wuzhi_if_needed(&self, frozen: &FrozenSession) -> Result<bool, CoreError> {
        let Some(ref storage_key) = frozen.storage_key else {
            return Ok(false);
        };
        if !self.inner.sessions.mark_wuzhi_activated(storage_key) {
            return Ok(false);
        }

        let url = format!(
            "{}/x/internal/gaia-gateway/ExClimbWuzhi",
            self.inner.config.api_base
        );
        let parsed = Url::parse(&url).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
        let req = self.inner.client.post(parsed.as_str()).json(&serde_json::json!({}));
        let req = self.apply_headers_for_url(
            req,
            &parsed,
            Some(&frozen.cookies),
            frozen.mid,
            RequestHeaderProfile::ExClimbWuzhi,
        )?;
        let resp = req.send().await?;
        if self.is_trusted_url(resp.url()) {
            let set_cookies = extract_set_cookies(resp.headers());
            self.inner
                .sessions
                .apply_set_cookie_to_frozen(frozen, &set_cookies)
                .await?;
        }
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_with_redirects(
        &self,
        mut method: Method,
        initial_url: &str,
        cookies: Option<&CookieMap>,
        mid: Option<u64>,
        profile: RequestHeaderProfile,
        mut form: Option<Vec<(String, String)>>,
        frozen_for_set_cookie: Option<&FrozenSession>,
    ) -> Result<Response, CoreError> {
        let mut current_url =
            Url::parse(initial_url).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;

        for hop in 0..=MAX_REDIRECTS {
            let mut req = self.inner.client.request(method.clone(), current_url.as_str());
            req = self.apply_headers_for_url(req, &current_url, cookies, mid, profile)?;
            if let Some(ref form_data) = form {
                req = req.form(form_data);
            }

            let resp = req.send().await?;
            let trusted_hop = self.is_trusted_url(resp.url());
            if let Some(frozen) = frozen_for_set_cookie.filter(|_| trusted_hop) {
                let set_cookies = extract_set_cookies(resp.headers());
                if !set_cookies.is_empty() {
                    self.inner
                        .sessions
                        .apply_set_cookie_to_frozen(frozen, &set_cookies)
                        .await?;
                }
            }

            if !resp.status().is_redirection() {
                return Ok(resp);
            }
            if hop == MAX_REDIRECTS {
                return Err(CoreError::InvalidUrl("too many redirects".to_string()));
            }
            let Some(location) = resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
                return Ok(resp);
            };
            current_url = current_url
                .join(location)
                .map_err(|err| CoreError::InvalidUrl(err.to_string()))?;

            let status = resp.status();
            if status == StatusCode::SEE_OTHER
                || ((status == StatusCode::MOVED_PERMANENTLY || status == StatusCode::FOUND)
                    && method == Method::POST)
            {
                method = Method::GET;
                form = None;
            }
        }

        Err(CoreError::InvalidUrl("redirect loop terminated".to_string()))
    }

    fn apply_headers_for_url(
        &self,
        mut req: RequestBuilder,
        url: &Url,
        cookies: Option<&CookieMap>,
        mid: Option<u64>,
        profile: RequestHeaderProfile,
    ) -> Result<RequestBuilder, CoreError> {
        if !self.is_trusted_url(url) {
            return Ok(req);
        }

        if let Some(cookie_map) = cookies {
            let cookie_header = build_cookie_header(cookie_map);
            if !cookie_header.is_empty() {
                let value = HeaderValue::from_str(&cookie_header)
                    .map_err(|err| CoreError::InvalidCookie(err.to_string()))?;
                req = req.header(COOKIE, value);
            }
        }

        match profile {
            RequestHeaderProfile::WebApi => {
                req = req
                    .header(USER_AGENT, DEFAULT_WEB_UA)
                    .header(REFERER, BILIBILI_REFERER)
                    .header(ORIGIN, BILIBILI_ORIGIN);
            }
            RequestHeaderProfile::LiveApi => {
                req = req
                    .header(USER_AGENT, DEFAULT_WEB_UA)
                    .header(REFERER, LIVE_REFERER)
                    .header(ORIGIN, LIVE_ORIGIN);
            }
            RequestHeaderProfile::PlayUrl | RequestHeaderProfile::ExClimbWuzhi => {
                req = req
                    .header(USER_AGENT, DART_PLAYURL_UA)
                    .header(REFERER, BILIBILI_REFERER)
                    .header(ORIGIN, BILIBILI_ORIGIN)
                    .header("app-key", APP_KEY_ANDROID64)
                    .header("x-bili-aurora-zone", AURORA_ZONE_SH001);
                if let Some(user_mid) = mid.filter(|&m| m > 0) {
                    req = req
                        .header("x-bili-mid", user_mid.to_string())
                        .header("x-bili-aurora-eid", compute_aurora_eid(user_mid));
                }
            }
        }

        Ok(req)
    }
}

fn origin_key(url: &Url) -> Option<OriginKey> {
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    Some((
        url.scheme().to_ascii_lowercase(),
        host,
        url.port_or_known_default(),
    ))
}

pub(crate) fn extract_set_cookies(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect()
}
