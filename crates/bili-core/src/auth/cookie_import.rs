// Ported from jay3-yy/BiliPai (LoginCookieImportPolicy.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use crate::error::CoreError;
use crate::session::types::CookieMap;

const COOKIE_PREFIX: &str = "cookie:";
const SET_COOKIE_PREFIX: &str = "set-cookie:";

pub fn parse_login_cookie_header(raw: &str) -> Result<CookieMap, CoreError> {
    if raw.contains(['\r', '\n']) {
        return Err(CoreError::InvalidCookie(
            "cookie header must not contain CR or LF".to_string(),
        ));
    }

    let trimmed = raw.trim_matches([' ', '\t']);
    let (body, is_set_cookie) = if let Some(rest) = strip_prefix_ascii_ci(trimmed, SET_COOKIE_PREFIX)
    {
        (rest.trim_matches([' ', '\t']), true)
    } else if let Some(rest) = strip_prefix_ascii_ci(trimmed, COOKIE_PREFIX) {
        (rest.trim_matches([' ', '\t']), false)
    } else {
        (trimmed, false)
    };

    if body.is_empty() {
        return Err(CoreError::InvalidCookie("cookie header is empty".to_string()));
    }

    let mut map = CookieMap::new();
    for segment in body.split(';') {
        let seg = segment.trim_matches([' ', '\t']);
        if seg.is_empty() {
            continue;
        }

        let Some((raw_name, raw_value)) = seg.split_once('=') else {
            if is_set_cookie && is_valueless_set_cookie_attr(seg) {
                continue;
            }
            return Err(CoreError::InvalidCookie(
                "cookie entry is missing '='".to_string(),
            ));
        };

        let name = raw_name.trim_matches([' ', '\t']);
        let value = raw_value.trim_matches([' ', '\t']);

        if is_set_cookie && is_set_cookie_attr_name(name) {
            continue;
        }

        if !is_valid_cookie_name(name) {
            return Err(CoreError::InvalidCookie(format!(
                "invalid cookie name: {name}"
            )));
        }
        if !is_valid_cookie_value(value) {
            return Err(CoreError::InvalidCookie(format!(
                "invalid value for cookie '{name}'"
            )));
        }

        map.insert(name.to_string(), value.to_string());
    }

    let has_sess_data = map
        .get("SESSDATA")
        .is_some_and(|v| !v.is_empty());
    if !has_sess_data {
        return Err(CoreError::InvalidCookie(
            "missing or empty SESSDATA".to_string(),
        ));
    }

    Ok(map)
}

fn strip_prefix_ascii_ci<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

fn is_valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| {
            matches!(b, 0x21..=0x7E)
                && !matches!(b, b';' | b'"' | b'\\' | b'=' | b',' | b'(' | b')' | b':')
        })
}

fn is_valid_cookie_value(value: &str) -> bool {
    value
        .bytes()
        .all(|b| matches!(b, 0x21..=0x7E) && !matches!(b, b';' | b'"' | b'\\'))
}

fn is_valueless_set_cookie_attr(attr: &str) -> bool {
    attr.eq_ignore_ascii_case("httponly")
        || attr.eq_ignore_ascii_case("secure")
        || attr.eq_ignore_ascii_case("partitioned")
}

fn is_set_cookie_attr_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("path")
        || name.eq_ignore_ascii_case("domain")
        || name.eq_ignore_ascii_case("expires")
        || name.eq_ignore_ascii_case("max-age")
        || name.eq_ignore_ascii_case("samesite")
}
