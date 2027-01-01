// Ported from jay3-yy/BiliPai (LoginPhonePolicy.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A phone region entry split into the SMS `cid` and the human dialing code.
///
/// The passport country `id` is what the SMS endpoints expect as `cid`; the
/// dialing code (`country_id`) is only shown in the UI prefix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneRegion {
    pub cid: i64,
    pub dialing_code: String,
    pub name: String,
    pub min_digits: u8,
    pub max_digits: u8,
    pub is_common: bool,
}

impl PhoneRegion {
    /// Validates a raw phone number's digit count against this region's range.
    pub fn matches_tel(&self, tel: &str) -> bool {
        let digits = tel.chars().filter(char::is_ascii_digit).count();
        digits >= usize::from(self.min_digits) && digits <= usize::from(self.max_digits)
    }
}

/// Parses the `web/generic/country/list` response into a flat region list.
pub fn parse_country_list(json: &Value) -> Vec<PhoneRegion> {
    let mut regions = Vec::new();
    collect_regions(json.pointer("/data/common"), true, &mut regions);
    collect_regions(json.pointer("/data/list"), false, &mut regions);
    if regions.is_empty() {
        collect_regions(json.pointer("/data"), false, &mut regions);
    }
    regions
}

fn collect_regions(node: Option<&Value>, is_common: bool, out: &mut Vec<PhoneRegion>) {
    let Some(value) = node else {
        return;
    };
    let items = if let Some(array) = value.as_array() {
        array.as_slice()
    } else if let Some(array) = value.get("list").and_then(Value::as_array) {
        array.as_slice()
    } else {
        return;
    };
    for item in items {
        if let Some(region) = region_from_json(item, is_common) {
            out.push(region);
        }
    }
}

fn region_from_json(item: &Value, is_common: bool) -> Option<PhoneRegion> {
    let cid = item.get("cid").or_else(|| item.get("id")).and_then(json_i64)?;
    if cid <= 0 {
        return None;
    }
    let dialing_code = item
        .get("country_id")
        .or_else(|| item.get("dialing_code"))
        .and_then(value_to_string)
        .unwrap_or_default();
    let name = item
        .get("name")
        .or_else(|| item.get("cname"))
        .or_else(|| item.get("country"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if name.is_empty() {
        return None;
    }
    let min_digits = item.get("min").and_then(json_u8).unwrap_or(1);
    let max_digits = item.get("max").and_then(json_u8).unwrap_or(20).max(min_digits);
    Some(PhoneRegion {
        cid,
        dialing_code,
        name,
        min_digits,
        max_digits,
        is_common,
    })
}

fn json_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|n| i64::try_from(n).ok()))
        .or_else(|| value.as_str().and_then(|s| s.parse::<i64>().ok()))
}

fn json_u8(value: &Value) -> Option<u8> {
    value
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .or_else(|| value.as_str().and_then(|s| s.parse::<u8>().ok()))
}

fn value_to_string(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_string)
        .or_else(|| value.as_i64().map(|n| n.to_string()))
        .or_else(|| value.as_u64().map(|n| n.to_string()))
}
