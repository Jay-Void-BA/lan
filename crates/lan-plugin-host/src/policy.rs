//! Host policy: the SSRF network guard, the per-invocation sandbox budget and the
//! capability gate.

use url::{Host, Url};

use crate::error::PluginError;
use crate::manifest::{BpxManifest, PluginPermission};

/// Default sandbox budget mirroring BiliPai's QuickJS limits (24 MiB / 1 MiB / 250 ms) plus
/// bridge call / storage caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxBudget {
    /// Maximum resident memory the sandbox may allocate (24 MiB).
    pub max_memory_bytes: usize,
    /// Maximum expression stack depth budget (1 MiB, tracked as a byte budget).
    pub max_stack_bytes: usize,
    /// Maximum CPU time per invocation in milliseconds.
    pub max_cpu_ms: u64,
    /// Maximum outbound HTTP calls per invocation.
    pub max_http_calls_per_invocation: u32,
    /// Maximum per-account storage size in bytes (256 KiB).
    pub max_storage_bytes: usize,
}

impl Default for SandboxBudget {
    fn default() -> Self {
        SandboxBudget {
            max_memory_bytes: 24 * 1024 * 1024,
            max_stack_bytes: 1024 * 1024,
            max_cpu_ms: 250,
            max_http_calls_per_invocation: 4,
            max_storage_bytes: 256 * 1024,
        }
    }
}

/// Strict outbound network policy (SSRF guard + optional per-plugin host allowlist).
#[derive(Debug, Clone, Default)]
pub struct NetworkPolicy {
    /// When set, only these hosts (exact or `*.suffix`) are reachable.
    pub host_allowlist: Option<Vec<String>>,
}

impl NetworkPolicy {
    /// A policy with no allowlist (SSRF checks only).
    pub fn new() -> Self {
        NetworkPolicy {
            host_allowlist: None,
        }
    }

    /// A policy restricted to the supplied hosts.
    pub fn with_allowlist(hosts: Vec<String>) -> Self {
        NetworkPolicy {
            host_allowlist: Some(hosts),
        }
    }

    /// Validate an outbound URL. Rejects non-HTTP(S) schemes, credentials, loopback,
    /// RFC1918 private networks, link-local / cloud-metadata addresses, IPv6 ULA and
    /// `.local` / `.localhost` host suffixes.
    pub fn validate_url(&self, raw: &str) -> Result<(), PluginError> {
        let url = Url::parse(raw)
            .map_err(|err| PluginError::SsrfBlocked(format!("invalid URL {raw}: {err}")))?;

        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return Err(PluginError::SsrfBlocked(format!(
                "scheme '{scheme}' is not allowed"
            )));
        }

        if !url.username().is_empty() || url.password().is_some() {
            return Err(PluginError::SsrfBlocked(
                "URLs with embedded credentials are rejected".to_string(),
            ));
        }

        let host = url
            .host()
            .ok_or_else(|| PluginError::SsrfBlocked("URL has no host".to_string()))?;

        match host {
            Host::Ipv4(addr) => check_ipv4(addr)?,
            Host::Ipv6(addr) => check_ipv6(addr)?,
            Host::Domain(domain) => check_domain(domain)?,
        }

        if let Some(allowlist) = &self.host_allowlist {
            let host_str = url
                .host_str()
                .ok_or_else(|| PluginError::SsrfBlocked("URL has no host".to_string()))?;
            if !host_allowed(host_str, allowlist) {
                return Err(PluginError::SsrfBlocked(format!(
                    "host '{host_str}' is not in the plugin allowlist"
                )));
            }
        }

        Ok(())
    }
}

fn check_ipv4(addr: std::net::Ipv4Addr) -> Result<(), PluginError> {
    let [a, b, _, _] = addr.octets();
    let blocked = a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168);
    if blocked {
        return Err(PluginError::SsrfBlocked(format!(
            "private / loopback / link-local IPv4 address {addr} is blocked"
        )));
    }
    Ok(())
}

fn check_ipv6(addr: std::net::Ipv6Addr) -> Result<(), PluginError> {
    if addr.is_loopback() || addr.is_unspecified() {
        return Err(PluginError::SsrfBlocked(format!(
            "loopback / unspecified IPv6 address {addr} is blocked"
        )));
    }
    if let Some(v4) = addr.to_ipv4_mapped() {
        return check_ipv4(v4);
    }
    let segments = addr.segments();
    let first = segments[0];
    let link_local = (first & 0xffc0) == 0xfe80;
    let unique_local = (first & 0xfe00) == 0xfc00;
    if link_local || unique_local {
        return Err(PluginError::SsrfBlocked(format!(
            "link-local / unique-local IPv6 address {addr} is blocked"
        )));
    }
    Ok(())
}

fn check_domain(domain: &str) -> Result<(), PluginError> {
    let lower = domain.to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.is_empty()
    {
        return Err(PluginError::SsrfBlocked(format!(
            "host '{domain}' is blocked"
        )));
    }
    Ok(())
}

fn host_allowed(host: &str, allowlist: &[String]) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    allowlist.iter().any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        if entry == "*" {
            return true;
        }
        if let Some(suffix) = entry.strip_prefix("*.") {
            return host == suffix || host.ends_with(&format!(".{suffix}"));
        }
        host == entry || host.ends_with(&format!(".{entry}"))
    })
}

/// Enforce that a manifest declares a capability, otherwise reject the call.
pub fn check_permission(
    manifest: &BpxManifest,
    required: PluginPermission,
) -> Result<(), PluginError> {
    if manifest.has_permission(required) {
        Ok(())
    } else {
        Err(PluginError::PermissionDenied(format!(
            "plugin '{}' did not declare the '{}' capability",
            manifest.id,
            required.id()
        )))
    }
}
