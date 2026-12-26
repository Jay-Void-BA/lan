// Ported from jay3-yy/BiliPai (AppSignUtils.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use std::collections::BTreeMap;

use md5::{Digest, Md5};

use crate::auth::wbi::encode_rfc3986;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppCredential {
    pub appkey: &'static str,
    pub appsec: &'static str,
}

impl AppCredential {
    pub const ANDROID_HD: Self = Self {
        appkey: "dfca71928277209b",
        appsec: "b5475a8825547a4fc26c7d518eaaa02e",
    };

    pub const TV: Self = Self {
        appkey: "4409e2ce8ffd12b8",
        appsec: "59b43e04ad6965f34319062b478f83dd",
    };

    pub const ANDROID: Self = Self {
        appkey: "1d8b6e7d45233436",
        appsec: "560c52ccd288fed045859ed18bffd973",
    };

    pub const ANDROID64: Self = Self {
        appkey: "783bbb7264451d82",
        appsec: "2653583c8873dea268ab9386918b1d65",
    };
}

pub fn sign_encoded(
    mut params: BTreeMap<String, String>,
    cred: AppCredential,
) -> BTreeMap<String, String> {
    params.remove("sign");
    params.insert("appkey".to_string(), cred.appkey.to_string());

    let mut payload = params
        .iter()
        .map(|(k, v)| format!("{}={}", encode_rfc3986(k), encode_rfc3986(v)))
        .collect::<Vec<_>>()
        .join("&");
    payload.push_str(cred.appsec);

    let sign = hex::encode(Md5::digest(payload.as_bytes()));
    params.insert("sign".to_string(), sign);
    params
}

pub fn sign_raw(
    mut params: BTreeMap<String, String>,
    cred: AppCredential,
) -> BTreeMap<String, String> {
    params.remove("sign");
    params.insert("appkey".to_string(), cred.appkey.to_string());

    let mut payload = params
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    payload.push_str(cred.appsec);

    let sign = hex::encode(Md5::digest(payload.as_bytes()));
    params.insert("sign".to_string(), sign);
    params
}
