//! Phase 6b: the frozen BiliPai BPX host bridge.
//!
//! Implements the four bridge surfaces a `.bpx.js` handler may call:
//! - `http` (`http_get` / `http_post`) - permission-checked and SSRF-guarded.
//! - `html` (`html_extract_text` / `html_select_attr`) - a lightweight pure-Rust extractor.
//! - `crypto` (SHA-256, MD5, HMAC-SHA256, Base64) - reuses the locked hashing crates.
//! - `storage` (per account isolated key-value) and a bounded per-plugin `log` ring.
//!
//! The actual socket transport is abstracted behind [`HttpTransport`], so the default build
//! stays pure Rust (no C dependencies); `lan-app` injects a `reqwest`-backed transport at the
//! adapter boundary described in the Slice 6 research doc.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use md5::Md5;
use sha2::{Digest, Sha256};

use crate::error::PluginError;
use crate::manifest::{BpxManifest, PluginPermission};
use crate::policy::{check_permission, NetworkPolicy, SandboxBudget};
use crate::storage::PluginStorage;
use crate::value::Value;

/// Maximum entries kept in a plugin's diagnostic log ring.
const LOG_RING_LIMIT: usize = 256;

/// A raw HTTP response returned by an [`HttpTransport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Response body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Lossy UTF-8 body (for bridge consumers).
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Pluggable HTTP transport. Implement this in `lan-app` with `reqwest` (or rely on
/// [`OfflineHttpTransport`] in tests / pure-Rust builds).
pub trait HttpTransport {
    /// Perform a GET request.
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse, PluginError>;
    /// Perform a POST request.
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<HttpResponse, PluginError>;
}

/// Default transport: performs no network IO. Used by the deterministic default build and tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineHttpTransport;

impl HttpTransport for OfflineHttpTransport {
    fn get(&self, _url: &str, _headers: &[(String, String)]) -> Result<HttpResponse, PluginError> {
        Err(PluginError::ScriptError(
            "no HTTP transport configured (offline build)".to_string(),
        ))
    }

    fn post(
        &self,
        _url: &str,
        _headers: &[(String, String)],
        _body: &[u8],
    ) -> Result<HttpResponse, PluginError> {
        Err(PluginError::ScriptError(
            "no HTTP transport configured (offline build)".to_string(),
        ))
    }
}

/// The host bridge handed to a running BPX script.
pub struct HostBridge {
    manifest: BpxManifest,
    network_policy: NetworkPolicy,
    budget: SandboxBudget,
    transport: Box<dyn HttpTransport>,
    storage: PluginStorage,
    logs: Vec<String>,
    http_calls: u32,
}

impl HostBridge {
    /// Create a bridge with the default budget, SSRF-only network policy and offline transport.
    pub fn new(manifest: BpxManifest, storage: PluginStorage) -> Self {
        HostBridge {
            manifest,
            network_policy: NetworkPolicy::new(),
            budget: SandboxBudget::default(),
            transport: Box::new(OfflineHttpTransport),
            storage,
            logs: Vec::new(),
            http_calls: 0,
        }
    }

    /// Override the outbound network policy.
    pub fn with_network_policy(mut self, policy: NetworkPolicy) -> Self {
        self.network_policy = policy;
        self
    }

    /// Override the sandbox budget.
    pub fn with_budget(mut self, budget: SandboxBudget) -> Self {
        self.budget = budget;
        self
    }

    /// Inject a real HTTP transport.
    pub fn set_transport(&mut self, transport: Box<dyn HttpTransport>) {
        self.transport = transport;
    }

    /// The manifest this bridge is bound to.
    pub fn manifest(&self) -> &BpxManifest {
        &self.manifest
    }

    /// Current diagnostic log entries.
    pub fn logs(&self) -> &[String] {
        &self.logs
    }

    /// Number of HTTP calls made in this invocation.
    pub fn http_calls(&self) -> u32 {
        self.http_calls
    }

    /// Reset per-invocation call counters (called between slot invocations).
    pub fn begin_invocation(&mut self) {
        self.http_calls = 0;
    }

    // ---- http surface -------------------------------------------------------

    /// Permission-checked, SSRF-guarded GET.
    pub fn http_get(&mut self, url: &str) -> Result<HttpResponse, PluginError> {
        check_permission(&self.manifest, PluginPermission::Network)?;
        self.network_policy.validate_url(url)?;
        self.account_http_call()?;
        self.transport.get(url, &[])
    }

    /// Permission-checked, SSRF-guarded POST.
    pub fn http_post(&mut self, url: &str, body: &[u8]) -> Result<HttpResponse, PluginError> {
        check_permission(&self.manifest, PluginPermission::Network)?;
        self.network_policy.validate_url(url)?;
        self.account_http_call()?;
        self.transport.post(url, &[], body)
    }

    fn account_http_call(&mut self) -> Result<(), PluginError> {
        if self.http_calls >= self.budget.max_http_calls_per_invocation {
            return Err(PluginError::BudgetExceeded(format!(
                "http call budget of {} per invocation exceeded",
                self.budget.max_http_calls_per_invocation
            )));
        }
        self.http_calls += 1;
        Ok(())
    }

    // ---- crypto surface -----------------------------------------------------

    /// Lowercase hex SHA-256.
    pub fn crypto_sha256(&self, input: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(input);
        hex::encode(hasher.finalize())
    }

    /// Lowercase hex MD5.
    pub fn crypto_md5(&self, input: &[u8]) -> String {
        let mut hasher = Md5::new();
        hasher.update(input);
        hex::encode(hasher.finalize())
    }

    /// Lowercase hex HMAC-SHA256.
    pub fn crypto_hmac_sha256(&self, key: &[u8], message: &[u8]) -> Result<String, PluginError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(key)
            .map_err(|err| PluginError::ScriptError(format!("bad HMAC key: {err}")))?;
        mac.update(message);
        Ok(hex::encode(mac.finalize().into_bytes()))
    }

    /// Standard Base64 encode.
    pub fn crypto_base64_encode(&self, input: &[u8]) -> String {
        STANDARD.encode(input)
    }

    /// Standard Base64 decode.
    pub fn crypto_base64_decode(&self, encoded: &str) -> Result<Vec<u8>, PluginError> {
        STANDARD
            .decode(encoded.trim())
            .map_err(|err| PluginError::ScriptError(format!("base64 decode failed: {err}")))
    }

    // ---- html surface -------------------------------------------------------

    /// Extract the normalised inner text of the first element matching `selector`.
    pub fn html_extract_text(&self, html: &str, selector: &str) -> String {
        let selector = parse_selector(selector);
        match locate_element(html, &selector) {
            Some((_tag, start, end)) => strip_tags(&html[start..end]),
            None => String::new(),
        }
    }

    /// Read an attribute (or `text`) of the first element matching `selector`.
    pub fn html_select_attr(&self, html: &str, selector: &str, attr: &str) -> Option<String> {
        let selector = parse_selector(selector);
        let (tag, start, end) = locate_element(html, &selector)?;
        if attr.eq_ignore_ascii_case("text") || attr == "__text__" {
            return Some(strip_tags(&html[start..end]));
        }
        tag.attrs
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(attr))
            .map(|(_, value)| value.clone())
    }

    // ---- storage surface ----------------------------------------------------

    /// Read a value from per-account storage (requires the `storage` capability).
    pub fn storage_get(&self, key: &str) -> Result<Option<String>, PluginError> {
        check_permission(&self.manifest, PluginPermission::Storage)?;
        Ok(self.storage.get(key).map(ToString::to_string))
    }

    /// Write a value into per-account storage (requires the `storage` capability).
    pub fn storage_set(&mut self, key: &str, value: &str) -> Result<(), PluginError> {
        check_permission(&self.manifest, PluginPermission::Storage)?;
        self.storage.set(key, value)
    }

    /// Delete a key from per-account storage (requires the `storage` capability).
    pub fn storage_delete(&mut self, key: &str) -> Result<bool, PluginError> {
        check_permission(&self.manifest, PluginPermission::Storage)?;
        self.storage.delete(key)
    }

    // ---- log surface --------------------------------------------------------

    /// Append a bounded diagnostic log entry.
    pub fn log(&mut self, level: &str, message: &str) {
        if self.logs.len() >= LOG_RING_LIMIT {
            self.logs.remove(0);
        }
        self.logs.push(format!("[{level}] {message}"));
    }

    // ---- bridge dispatch ----------------------------------------------------

    /// Dispatch a bridge call by its dotted path (e.g. `BiliPai.crypto.sha256`).
    pub fn invoke_bridge(&mut self, path: &str, args: &[Value]) -> Result<Value, PluginError> {
        match path {
            "BiliPai.crypto.sha256" | "BiliPai.crypto.sha256Hex" => {
                let input = arg_string(args, 0)?;
                Ok(Value::String(self.crypto_sha256(input.as_bytes())))
            }
            "BiliPai.crypto.md5" => {
                let input = arg_string(args, 0)?;
                Ok(Value::String(self.crypto_md5(input.as_bytes())))
            }
            "BiliPai.crypto.hmacSha256" => {
                let key = arg_string(args, 0)?;
                let message = arg_string(args, 1)?;
                let digest = self.crypto_hmac_sha256(key.as_bytes(), message.as_bytes())?;
                Ok(Value::String(digest))
            }
            "BiliPai.crypto.base64Encode" => {
                let input = arg_string(args, 0)?;
                Ok(Value::String(self.crypto_base64_encode(input.as_bytes())))
            }
            "BiliPai.crypto.base64Decode" => {
                let input = arg_string(args, 0)?;
                let bytes = self.crypto_base64_decode(&input)?;
                Ok(Value::String(String::from_utf8_lossy(&bytes).into_owned()))
            }
            "BiliPai.html.extractText" | "BiliPai.html.parse" => {
                let html = arg_string(args, 0)?;
                let selector = arg_string(args, 1).unwrap_or_else(|_| "body".to_string());
                Ok(Value::String(self.html_extract_text(&html, &selector)))
            }
            "BiliPai.html.selectAttr" => {
                let html = arg_string(args, 0)?;
                let selector = arg_string(args, 1)?;
                let attr = arg_string(args, 2)?;
                Ok(match self.html_select_attr(&html, &selector, &attr) {
                    Some(value) => Value::String(value),
                    None => Value::Null,
                })
            }
            "BiliPai.storage.get" | "BiliPai.storageGet" => {
                let key = arg_string(args, 0)?;
                Ok(match self.storage_get(&key)? {
                    Some(value) => Value::String(value),
                    None => Value::Null,
                })
            }
            "BiliPai.storage.set" | "BiliPai.storageSet" => {
                let key = arg_string(args, 0)?;
                let value = arg_string(args, 1)?;
                self.storage_set(&key, &value)?;
                Ok(Value::Null)
            }
            "BiliPai.storage.delete" | "BiliPai.storageDelete" => {
                let key = arg_string(args, 0)?;
                Ok(Value::Bool(self.storage_delete(&key)?))
            }
            "BiliPai.http.get" => {
                let url = arg_string(args, 0)?;
                let response = self.http_get(&url)?;
                Ok(http_response_value(&response))
            }
            "BiliPai.http.post" => {
                let url = arg_string(args, 0)?;
                let body = arg_string(args, 1).unwrap_or_default();
                let response = self.http_post(&url, body.as_bytes())?;
                Ok(http_response_value(&response))
            }
            "BiliPai.log" | "console.log" => {
                let (level, message) = match args {
                    [single] => ("info".to_string(), single.to_display_string()),
                    [level, message, ..] => (level.to_display_string(), message.to_display_string()),
                    [] => ("info".to_string(), String::new()),
                };
                self.log(&level, &message);
                Ok(Value::Null)
            }
            other => Err(PluginError::ScriptError(format!(
                "unknown bridge function: {other}"
            ))),
        }
    }
}

fn arg_string(args: &[Value], index: usize) -> Result<String, PluginError> {
    args.get(index)
        .map(Value::to_display_string)
        .ok_or_else(|| PluginError::ScriptError(format!("missing bridge argument #{index}")))
}

fn http_response_value(response: &HttpResponse) -> Value {
    Value::object(vec![
        ("status", Value::Number(f64::from(response.status))),
        ("body", Value::String(response.body_text())),
        ("headerCount", Value::Number(response.headers.len() as f64)),
    ])
}

// ---- lightweight HTML helpers ---------------------------------------------

#[derive(Debug, Default)]
struct Selector {
    tag: Option<String>,
    class: Option<String>,
    id: Option<String>,
}

#[derive(Debug, Default)]
struct Tag {
    is_close: bool,
    self_closing: bool,
    name: String,
    attrs: Vec<(String, String)>,
}

fn parse_selector(raw: &str) -> Selector {
    let raw = raw.trim();
    if raw.is_empty() || raw == "*" {
        return Selector::default();
    }
    if let Some(rest) = raw.strip_prefix('#') {
        return Selector {
            id: Some(rest.to_string()),
            ..Selector::default()
        };
    }
    if let Some(rest) = raw.strip_prefix('.') {
        return Selector {
            class: Some(rest.to_string()),
            ..Selector::default()
        };
    }
    if let Some(index) = raw.find('.') {
        return Selector {
            tag: Some(raw[..index].to_string()),
            class: Some(raw[index + 1..].to_string()),
            id: None,
        };
    }
    if let Some(index) = raw.find('#') {
        return Selector {
            tag: Some(raw[..index].to_string()),
            class: None,
            id: Some(raw[index + 1..].to_string()),
        };
    }
    Selector {
        tag: Some(raw.to_string()),
        ..Selector::default()
    }
}

fn locate_element(html: &str, selector: &Selector) -> Option<(Tag, usize, usize)> {
    let mut cursor = 0usize;
    while let Some(relative) = html[cursor..].find('<') {
        let start = cursor + relative;
        let rest = &html[start + 1..];
        if rest.starts_with('!') || rest.starts_with('?') {
            match html[start..].find('>') {
                Some(end) => {
                    cursor = start + end + 1;
                    continue;
                }
                None => return None,
            }
        }
        let close_offset = html[start..].find('>')?;
        let tag = parse_tag(&html[start + 1..start + close_offset]);
        if tag.is_close || tag.self_closing {
            cursor = start + close_offset + 1;
            continue;
        }
        if element_matches(&tag, selector) {
            let content_start = start + close_offset + 1;
            if let Some(content_end) = find_matching_close(html, content_start, &tag.name) {
                return Some((tag, content_start, content_end));
            }
            return Some((tag, content_start, html.len()));
        }
        cursor = start + close_offset + 1;
    }
    None
}

fn find_matching_close(html: &str, from: usize, name: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut cursor = from;
    while let Some(relative) = html[cursor..].find('<') {
        let start = cursor + relative;
        let close_offset = html[start..].find('>')?;
        let tag = parse_tag(&html[start + 1..start + close_offset]);
        if tag.is_close {
            if tag.name.eq_ignore_ascii_case(name) {
                depth -= 1;
                if depth == 0 {
                    return Some(start);
                }
            }
            cursor = start + close_offset + 1;
        } else if tag.self_closing {
            cursor = start + close_offset + 1;
        } else {
            if tag.name.eq_ignore_ascii_case(name) {
                depth += 1;
            }
            cursor = start + close_offset + 1;
        }
    }
    None
}

fn parse_tag(content: &str) -> Tag {
    let trimmed = content.trim();
    let is_close = trimmed.starts_with('/');
    let mut body = if is_close { trimmed[1..].trim() } else { trimmed };
    let self_closing = body.ends_with('/');
    if self_closing {
        body = body[..body.len() - 1].trim_end();
    }
    let name_end = body
        .find(|ch: char| ch.is_whitespace())
        .unwrap_or(body.len());
    let name = body[..name_end].trim().to_ascii_lowercase();
    let attrs = if name_end < body.len() {
        parse_attrs(&body[name_end..])
    } else {
        Vec::new()
    };
    Tag {
        is_close,
        self_closing,
        name,
        attrs,
    }
}

fn parse_attrs(input: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = input.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < chars.len() && chars[i] != '=' && !chars[i].is_whitespace() {
            i += 1;
        }
        if name_start == i {
            if i < chars.len() {
                i += 1;
            }
            continue;
        }
        let name: String = chars[name_start..i].iter().collect();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            let mut value = String::new();
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                i += 1;
                while i < chars.len() && chars[i] != quote {
                    value.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
            } else {
                while i < chars.len() && !chars[i].is_whitespace() {
                    value.push(chars[i]);
                    i += 1;
                }
            }
            out.push((name.to_ascii_lowercase(), value));
        } else {
            out.push((name.to_ascii_lowercase(), String::new()));
        }
    }
    out
}

fn element_matches(tag: &Tag, selector: &Selector) -> bool {
    if let Some(expected_tag) = &selector.tag {
        if !expected_tag.eq_ignore_ascii_case(&tag.name) {
            return false;
        }
    }
    if let Some(expected_id) = &selector.id {
        let found = tag
            .attrs
            .iter()
            .any(|(name, value)| name == "id" && value == expected_id);
        if !found {
            return false;
        }
    }
    if let Some(expected_class) = &selector.class {
        let found = tag.attrs.iter().any(|(name, value)| {
            name == "class" && value.split_whitespace().any(|class| class == expected_class.as_str())
        });
        if !found {
            return false;
        }
    }
    true
}

fn strip_tags(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut in_tag = false;
    for ch in inner.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    collapse_whitespace(&decode_entities(&out))
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}
