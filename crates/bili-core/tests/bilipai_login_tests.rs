// Offline tests for the BiliPai 6-method login parity and decluttered settings.
// All network flows are exercised against wiremock; no CAPTCHA is solved.

use std::collections::BTreeMap;
use std::sync::Arc;

use bili_core::auth::{
    export_transfer_qr_payload, import_transfer_qr_payload, modpow_bytes, pkcs1v15_pad,
    AppCredential, AuthService, LoginMethod, OfficialQrTarget, PasswordLoginOutcome, QrPollState,
    RsaPublicKey, SmsLoginOutcome, TransferPayload, UserCaptchaCompletion,
    DEFAULT_TRANSFER_TTL_MS,
};
use bili_core::http::{BiliHttpClient, BiliHttpClientConfig};
use bili_core::session::{
    storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession, CookieMap,
    MemorySessionStore, SessionManager,
};
use bili_core::{LanSettings, SettingsCategory, SettingsStore};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// A disposable 512-bit RSA public key used only to exercise the pure-Rust parser and
// PKCS#1 v1.5 padding. It is not a secret and is not used anywhere outside this test.
const TEST_RSA_PEM: &str = "-----BEGIN PUBLIC KEY-----\nMFwwDQYJKoZIhvcNAQEBBQADSwAwSAJBAOrhEjgjQP2G9HMC+2YvJmuSu+pjVBUa\n+y/bHHe7Ictg80MzdzWPz6LuO0DKbnHFNKXUDy+DdGMYHIul8cdFxQ8CAwEAAQ==\n-----END PUBLIC KEY-----";
const TEST_RSA_N_HEX: &str = "eae112382340fd86f47302fb662f266b92bbea6354151afb2fdb1c77bb21cb60f3433377358fcfa2ee3b40ca6e71c534a5d40f2f837463181c8ba5f1c745c50f";
const TEST_RSA_D_HEX: &str = "d900aab98cf0ad8b72eb9394bb3ad2af4e79293b2de2f5f39eaa3c69ee4d71bcd2c8181c445674300cb4d12411fffa9d0a2a1caf0ec774fed043912e240d5461";

fn make_auth_service(server: &MockServer) -> (AuthService, SessionManager) {
    let store = Arc::new(MemorySessionStore::new());
    let sessions = SessionManager::new(store);
    let config = BiliHttpClientConfig::with_bases(
        server.uri(),
        server.uri(),
        server.uri(),
        server.uri(),
    );
    let http = BiliHttpClient::new_with_config(sessions.clone(), config).expect("http client");
    (AuthService::new(http), sessions)
}

fn sample_session(sess: &str, mid: u64) -> AccountCookieSession {
    AccountCookieSession {
        storage_key: storage_key_for_sessdata(sess),
        mid,
        uname: format!("user_{mid}"),
        face: String::new(),
        sess_data: sess.to_string(),
        bili_jct: format!("jct_{mid}"),
        dede_user_id: mid.to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1,
    }
}

fn form_of(req: &wiremock::Request) -> BTreeMap<String, String> {
    url::form_urlencoded::parse(&req.body).into_owned().collect()
}

fn hex_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index + 1 < bytes.len() {
        let high = (bytes[index] as char).to_digit(16).expect("hex high nibble") as u8;
        let low = (bytes[index + 1] as char).to_digit(16).expect("hex low nibble") as u8;
        out.push((high << 4) | low);
        index += 2;
    }
    out
}

// ---------- 1. Android-HD QR (default high-quality method) ----------

#[tokio::test]
async fn android_hd_qr_sign_and_poll_issues_android_hd_session() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/auth_code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "url": "https://passport.bilibili.com/x/passport-tv-login/h5/qrcode/auth?auth_code=hd_code_1",
                "auth_code": "hd_code_1"
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "token_info": {
                    "mid": 4321,
                    "access_token": "hd_access_1",
                    "refresh_token": "hd_refresh_1"
                },
                "cookie_info": {
                    "cookies": [
                        { "name": "SESSDATA", "value": "hd_sess_1" },
                        { "name": "bili_jct", "value": "hd_jct_1" },
                        { "name": "DedeUserID", "value": "4321" }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": true, "mid": 4321, "uname": "HdUser", "face": "" }
        })))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    let challenge = auth.request_android_hd_qr().await.expect("request android hd qr");
    assert_eq!(challenge.token, "hd_code_1");
    assert_eq!(AppCredential::ANDROID_HD.appkey, "dfca71928277209b");
    assert_eq!(
        AppCredential::ANDROID_HD.appsec,
        "b5475a8825547a4fc26c7d518eaaa02e"
    );
    assert_eq!(LoginMethod::ALL[0], LoginMethod::AndroidHdQr);

    let requests = server.received_requests().await.expect("requests");
    let form = form_of(&requests[0]);
    assert_eq!(
        form.get("appkey").map(String::as_str),
        Some(AppCredential::ANDROID_HD.appkey)
    );
    assert_eq!(form.get("mobi_app").map(String::as_str), Some("android_hd"));
    assert!(form.get("sign").is_some_and(|sign| sign.len() == 32));

    match auth.poll_android_hd_qr("hd_code_1").await.expect("poll") {
        QrPollState::Confirmed(session) => {
            assert_eq!(session.mid, 4321);
            assert_eq!(session.uname, "HdUser");
            assert_eq!(session.access_token.as_deref(), Some("hd_access_1"));
            assert_eq!(session.refresh_token.as_deref(), Some("hd_refresh_1"));
            assert_eq!(
                session.access_token_platform,
                Some(AccessTokenPlatform::AndroidHd)
            );
        }
        other => panic!("expected Confirmed, got {other:?}"),
    }
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(4321));
}

// ---------- 2. Official TV-scan authorization of another device ----------

#[tokio::test]
async fn official_tv_scan_authorizes_web_and_tv_devices() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/web/qrcode/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0, "message": "ok"})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/h5/qrcode/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0, "message": "ok"})))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    let mut session = sample_session("official_sess", 2468);
    session.access_token = Some("acc_key_1".to_string());
    session.access_token_platform = Some(AccessTokenPlatform::AndroidHd);
    let mut jar = CookieMap::new();
    jar.insert("SESSDATA".to_string(), "official_sess".to_string());
    sessions.upsert_and_activate(session, jar).await.expect("activate");

    let web = auth
        .authorize_official_qr(
            "https://passport.bilibili.com/h5-app/passport/login/scan?qrcode_key=web_key_9",
        )
        .await
        .expect("web authorize");
    assert!(web.confirmed);
    assert_eq!(web.target, OfficialQrTarget::Web);

    let tv = auth
        .authorize_official_qr(
            "https://passport.bilibili.com/x/passport-tv-login/h5/qrcode/auth?auth_code=tv_code_9",
        )
        .await
        .expect("tv authorize");
    assert!(tv.confirmed);
    assert_eq!(tv.target, OfficialQrTarget::Tv);

    let requests = server.received_requests().await.expect("requests");
    let web_req = requests
        .iter()
        .find(|req| req.url.path() == "/x/passport-login/web/qrcode/confirm")
        .expect("web confirm request");
    let web_form = form_of(web_req);
    assert_eq!(
        web_form.get("appkey").map(String::as_str),
        Some(AppCredential::ANDROID_HD.appkey)
    );
    assert_eq!(web_form.get("access_key").map(String::as_str), Some("acc_key_1"));
    assert_eq!(web_form.get("qrcode_key").map(String::as_str), Some("web_key_9"));

    let tv_req = requests
        .iter()
        .find(|req| req.url.path() == "/x/passport-tv-login/h5/qrcode/confirm")
        .expect("tv confirm request");
    let tv_form = form_of(tv_req);
    assert_eq!(tv_form.get("scanning_type").map(String::as_str), Some("1"));
    assert_eq!(tv_form.get("auth_code").map(String::as_str), Some("tv_code_9"));
}

// ---------- 3. SMS captcha -> completion -> send -> login & -105 re-challenge ----------

#[tokio::test]
async fn sms_login_captcha_send_login_and_rechallenge() {
    // ---- Server A: region list, captcha, SMS send and a -105 re-challenge ----
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/passport-login/captcha"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "type": "geetest",
                "token": "cap_token_1",
                "geetest": { "gt": "gt_1", "challenge": "ch_1" }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/web/generic/country/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "common": [
                    { "cid": 1, "country_id": "86", "name": "中国大陆", "min": 11, "max": 11 }
                ],
                "list": [
                    { "cid": 1, "country_id": "86", "name": "中国大陆", "min": 11, "max": 11 },
                    { "cid": 44, "country_id": "1", "name": "美国", "min": 10, "max": 10 }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/sms/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "hash": "hash_salt", "key": TEST_RSA_PEM }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/login/sms"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -105,
            "message": "need captcha",
            "data": {
                "url": "https://www.geetest.com/challenge?gt=gt_2&challenge=ch_2",
                "token": "cap_token_2"
            }
        })))
        .mount(&server)
        .await;

    let (auth, _sessions) = make_auth_service(&server);

    let regions = auth.fetch_phone_regions().await.expect("phone regions");
    assert_eq!(regions.len(), 3);
    assert_eq!(regions[0].cid, 1);
    assert!(regions[0].is_common);
    assert_eq!(regions[0].dialing_code, "86");

    let challenge = auth.request_captcha_challenge().await.expect("captcha");
    assert_eq!(challenge.gt, "gt_1");
    assert_eq!(challenge.challenge, "ch_1");
    assert_eq!(challenge.token, "cap_token_1");
    assert_eq!(challenge.key_type, "geetest");
    assert!(challenge.user_verify_url.contains("gt_1"));

    let completion = UserCaptchaCompletion {
        validate: "val_1".to_string(),
        seccode: "sec_1".to_string(),
        challenge: "ch_1".to_string(),
    };
    auth.send_sms_code(1, "13800001111", &completion)
        .await
        .expect("send sms");

    let requests = server.received_requests().await.expect("requests");
    let send_req = requests
        .iter()
        .find(|req| req.url.path() == "/x/passport-login/sms/send")
        .expect("sms send request");
    let send_form = form_of(send_req);
    assert_eq!(send_form.get("cid").map(String::as_str), Some("1"));
    assert_eq!(send_form.get("gee_validate").map(String::as_str), Some("val_1"));
    assert_eq!(send_form.get("gee_seccode").map(String::as_str), Some("sec_1"));
    assert_eq!(
        send_form.get("appkey").map(String::as_str),
        Some(AppCredential::ANDROID_HD.appkey)
    );

    match auth
        .login_with_sms(1, "13800001111", "123456")
        .await
        .expect("sms login rechallenge")
    {
        SmsLoginOutcome::NeedCaptcha(rechallenge) => {
            assert_eq!(rechallenge.gt, "gt_2");
            assert_eq!(rechallenge.challenge, "ch_2");
            assert_eq!(rechallenge.token, "cap_token_2");
        }
        other => panic!("expected NeedCaptcha, got {other:?}"),
    }

    // ---- Server B: successful SMS login issues a session ----
    let success_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "hash": "hash_salt", "key": TEST_RSA_PEM }
        })))
        .mount(&success_server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/passport-login/login/sms"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "token_info": { "mid": 9001, "access_token": "sms_access" },
                "cookie_info": {
                    "cookies": [
                        { "name": "SESSDATA", "value": "sms_sess" },
                        { "name": "bili_jct", "value": "sms_jct" },
                        { "name": "DedeUserID", "value": "9001" }
                    ]
                }
            }
        })))
        .mount(&success_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": true, "mid": 9001, "uname": "SmsUser", "face": "" }
        })))
        .mount(&success_server)
        .await;

    let (success_auth, success_sessions) = make_auth_service(&success_server);
    match success_auth
        .login_with_sms(1, "13800001111", "123456")
        .await
        .expect("sms login success")
    {
        SmsLoginOutcome::Success(session) => {
            assert_eq!(session.mid, 9001);
            assert_eq!(session.uname, "SmsUser");
            assert_eq!(session.access_token.as_deref(), Some("sms_access"));
        }
        other => panic!("expected Success, got {other:?}"),
    }
    assert_eq!(
        success_sessions.active_session().await.map(|s| s.mid),
        Some(9001)
    );
}

// ---------- 4. Pure-Rust RSA-PKCS#1 v1.5 parsing and encryption ----------

#[test]
fn rsa_pkcs1_pem_parsing_and_encryption_math() {
    let key = RsaPublicKey::from_pem_spki(TEST_RSA_PEM).expect("parse PEM SPKI");
    assert_eq!(key.key_size_bytes(), 64);
    assert_eq!(key.exponent_be(), vec![0x01, 0x00, 0x01]);
    assert_eq!(key.modulus_be(), hex_bytes(TEST_RSA_N_HEX));

    let padded = pkcs1v15_pad(b"hello-lan", 64).expect("pkcs1 pad");
    assert_eq!(padded.len(), 64);
    assert_eq!(padded[0], 0x00);
    assert_eq!(padded[1], 0x02);
    let separator = padded
        .iter()
        .skip(2)
        .position(|&byte| byte == 0)
        .expect("separator byte")
        + 2;
    assert!(separator >= 10, "padding must be at least 8 bytes");
    assert!(padded[2..separator].iter().all(|&byte| byte != 0));
    assert_eq!(&padded[separator + 1..], &b"hello-lan"[..]);

    // Mathematical check: c = padded^e mod n, then c^d mod n must recover padded.
    let cipher = key.raw_public_op(&padded).expect("raw public op");
    let recovered = modpow_bytes(&cipher, &hex_bytes(TEST_RSA_D_HEX), &key.modulus_be());
    assert_eq!(recovered, padded, "c^d mod n must equal padded message");

    // Full `encrypt` produces k-byte ciphertexts that differ per call (fresh PS).
    let first = key.encrypt(b"hello-lan").expect("encrypt 1");
    let second = key.encrypt(b"hello-lan").expect("encrypt 2");
    assert_eq!(first.len(), 64);
    assert_ne!(first, second);
}

// ---------- 5. Password login (success) ----------

#[tokio::test]
async fn password_login_success_issues_session() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "hash": "hash_salt", "key": TEST_RSA_PEM }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/oauth2/login"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "status": 0,
                "token_info": {
                    "mid": 7001,
                    "access_token": "pw_access",
                    "refresh_token": "pw_refresh"
                },
                "cookie_info": {
                    "cookies": [
                        { "name": "SESSDATA", "value": "pw_sess" },
                        { "name": "bili_jct", "value": "pw_jct" },
                        { "name": "DedeUserID", "value": "7001" }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": true, "mid": 7001, "uname": "PwUser", "face": "" }
        })))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    match auth
        .login_with_password("alice", "secret")
        .await
        .expect("password login")
    {
        PasswordLoginOutcome::Success(session) => {
            assert_eq!(session.mid, 7001);
            assert_eq!(session.uname, "PwUser");
            assert_eq!(session.access_token.as_deref(), Some("pw_access"));
            assert_eq!(session.refresh_token.as_deref(), Some("pw_refresh"));
        }
        other => panic!("expected Success, got {other:?}"),
    }
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(7001));

    let requests = server.received_requests().await.expect("requests");
    let login_req = requests
        .iter()
        .find(|req| req.url.path() == "/x/passport-login/oauth2/login")
        .expect("login request");
    let form = form_of(login_req);
    let password_field = form.get("password").expect("password field present");
    assert_ne!(password_field.as_str(), "secret");
    assert_eq!(
        form.get("appkey").map(String::as_str),
        Some(AppCredential::ANDROID_HD.appkey)
    );
    assert_eq!(form.get("permission").map(String::as_str), Some("ALL"));
}

// ---------- 6. Password login status=2 safe-center risk flow ----------

#[tokio::test]
async fn password_login_status2_safe_center_flow() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "hash": "hash_salt", "key": TEST_RSA_PEM }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/oauth2/login"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "status": 2,
                "url": "https://passport.bilibili.com/x/safecenter/verify?tmp_token=tmp_tok&request_id=req_id&source=main_web"
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/safecenter/user/info"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "account": "138****1111", "country_code": "86", "tel": "13800001111" }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/safecenter/common/sms/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/safecenter/login/tel/verify"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "token": "verify_tok" }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-login/oauth2/access_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "token_info": {
                    "mid": 7002,
                    "access_token": "sc_access",
                    "refresh_token": "sc_refresh"
                },
                "cookie_info": {
                    "cookies": [
                        { "name": "SESSDATA", "value": "sc_sess" },
                        { "name": "bili_jct", "value": "sc_jct" },
                        { "name": "DedeUserID", "value": "7002" }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": true, "mid": 7002, "uname": "ScUser", "face": "" }
        })))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);

    let challenge = match auth
        .login_with_password("bob", "secret")
        .await
        .expect("password login risk")
    {
        PasswordLoginOutcome::NeedSafeCenterRisk(challenge) => challenge,
        other => panic!("expected NeedSafeCenterRisk, got {other:?}"),
    };
    assert_eq!(challenge.tmp_token, "tmp_tok");
    assert_eq!(challenge.request_id, "req_id");
    assert_eq!(challenge.source, "main_web");

    let info = auth
        .fetch_safecenter_info(&challenge)
        .await
        .expect("safe center info");
    assert_eq!(info.tel, "13800001111");
    assert_eq!(info.country_code, "86");

    auth.send_safecenter_sms(&challenge)
        .await
        .expect("safe center sms");
    let verify_token = auth
        .verify_safecenter_sms(&challenge, "654321")
        .await
        .expect("safe center verify");
    assert_eq!(verify_token, "verify_tok");

    let session = auth
        .exchange_safecenter_token(&verify_token)
        .await
        .expect("safe center exchange");
    assert_eq!(session.mid, 7002);
    assert_eq!(session.access_token.as_deref(), Some("sc_access"));
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(7002));
}

// ---------- 7. BiliPaiTransfer encrypted QR round-trip ----------

#[test]
fn bilipai_transfer_roundtrip_wrong_pin_and_expiry() {
    let session = sample_session("transfer_sess_secret", 5555);
    let payload = TransferPayload::new(&session, 1_000, DEFAULT_TRANSFER_TTL_MS)
        .with_content(Some("{\"theme\":\"dark\"}".to_string()), None);

    let encoded = export_transfer_qr_payload(&payload, "246810").expect("export");
    assert!(encoded.starts_with("lan-transfer://v1/"));
    assert!(!encoded.contains(&session.sess_data));
    assert!(!encoded.contains("transfer_sess_secret"));

    let decoded =
        import_transfer_qr_payload(&encoded, "246810", 2_000).expect("import with correct pin");
    assert_eq!(decoded, payload);
    assert_eq!(decoded.session.to_session().sess_data, "transfer_sess_secret");

    // Wrong PIN must be rejected.
    assert!(import_transfer_qr_payload(&encoded, "000000", 2_000).is_err());

    // Expired payload must be rejected even with the correct PIN.
    let expired = TransferPayload::new(&session, 1_000, 500);
    let expired_encoded = export_transfer_qr_payload(&expired, "246810").expect("export expired");
    assert!(import_transfer_qr_payload(&expired_encoded, "246810", 2_000).is_err());
    assert!(import_transfer_qr_payload(&expired_encoded, "246810", 1_400).is_ok());
}

// ---------- 8. Decluttered 8-category settings with Developer pinned last ----------

#[test]
fn settings_decluttered_categories_and_new_defaults() {
    let defaults = LanSettings::default();
    assert!(defaults.close_video_minimizes_to_bar);
    assert!(defaults.mini_bar_live_video_preview);

    let descriptors = SettingsStore::category_descriptors();
    assert_eq!(descriptors.len(), 8);

    let expected = [
        (SettingsCategory::AppearanceMotion, "外观与动效"),
        (SettingsCategory::PlaybackHabits, "播放习惯"),
        (SettingsCategory::DanmakuDisplay, "弹幕显示"),
        (SettingsCategory::DownloadCache, "下载与缓存"),
        (SettingsCategory::AccountPrivacy, "账号与隐私"),
        (SettingsCategory::PluginCenter, "插件中心"),
        (SettingsCategory::AboutHelp, "帮助与关于"),
        (SettingsCategory::Developer, "开发者"),
    ];
    for (index, (category, title)) in expected.iter().enumerate() {
        assert_eq!(descriptors[index].category, *category);
        assert_eq!(descriptors[index].title, *title);
        assert_eq!(SettingsCategory::ALL[index], *category);
    }
    assert_eq!(SettingsCategory::ALL.len(), 8);
    assert_eq!(descriptors[7].category, SettingsCategory::Developer);

    // Everyday categories must not leak engineering jargon.
    let forbidden = ["AV1", "AMediaCodec", "zig-core", "SHA-256", "ms", "·"];
    for meta in descriptors.iter().take(7) {
        for token in forbidden {
            assert!(
                !meta.title.contains(token),
                "title {} leaks jargon {token}",
                meta.title
            );
            assert!(
                !meta.subtitle.contains(token),
                "subtitle {} leaks jargon {token}",
                meta.subtitle
            );
        }
    }
    assert!(descriptors
        .iter()
        .all(|meta| !meta.title.is_empty() && !meta.subtitle.is_empty()));
    assert!(!descriptors[7].subtitle.contains('\u{00B7}'));

    // Backward-compatible partial JSON still fills the new defaults.
    let loaded: LanSettings =
        serde_json::from_str("{\"turnstile_3d\": false}").expect("partial settings json");
    assert!(!loaded.turnstile_3d);
    assert!(loaded.close_video_minimizes_to_bar);
    assert!(loaded.mini_bar_live_video_preview);
}
