use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use bili_core::auth::{sign_encoded, sign_raw, AppCredential, WbiKeys};
use bili_core::http::{
    compute_aurora_eid, rewrite_watch_history_form, BiliHttpClient, BiliHttpClientConfig,
    RequestHeaderProfile, APP_KEY_ANDROID64, AURORA_ZONE_SH001, DART_PLAYURL_UA,
};
use bili_core::session::{
    storage_key_for_sessdata, AccountCookieSession, AccountPurpose, CookieMap,
    FileCipherSessionStore, MemorySessionStore, SessionManager, SessionStore, StoreError,
};
use md5::{Digest, Md5};
use reqwest::Method;
use serde_json::json;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn make_account(mid: u64, sess: &str, jct: &str, uname: &str) -> (AccountCookieSession, CookieMap) {
    let session = AccountCookieSession {
        storage_key: storage_key_for_sessdata(sess),
        mid,
        uname: uname.to_string(),
        face: String::new(),
        sess_data: sess.to_string(),
        bili_jct: jct.to_string(),
        dede_user_id: mid.to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1_700_000_000_000,
    };
    let mut cookies = CookieMap::new();
    cookies.insert("SESSDATA".to_string(), sess.to_string());
    cookies.insert("bili_jct".to_string(), jct.to_string());
    cookies.insert("DedeUserID".to_string(), mid.to_string());
    (session, cookies)
}

fn temp_store_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lan-bili-core-{label}-{}", Uuid::new_v4()))
}

#[test]
fn app_sign_encoded_and_raw_match_reference_md5() {
    assert_eq!(AppCredential::ANDROID_HD.appkey, "dfca71928277209b");
    assert_eq!(
        AppCredential::ANDROID_HD.appsec,
        "b5475a8825547a4fc26c7d518eaaa02e"
    );
    assert_eq!(AppCredential::TV.appkey, "4409e2ce8ffd12b8");
    assert_eq!(
        AppCredential::TV.appsec,
        "59b43e04ad6965f34319062b478f83dd"
    );
    assert_eq!(AppCredential::ANDROID.appkey, "1d8b6e7d45233436");
    assert_eq!(
        AppCredential::ANDROID.appsec,
        "560c52ccd288fed045859ed18bffd973"
    );
    assert_eq!(AppCredential::ANDROID64.appkey, "783bbb7264451d82");
    assert_eq!(
        AppCredential::ANDROID64.appsec,
        "2653583c8873dea268ab9386918b1d65"
    );

    let mut params = BTreeMap::new();
    params.insert("q".to_string(), "hello world".to_string());
    params.insert("a".to_string(), "1".to_string());
    params.insert("sign".to_string(), "stale".to_string());

    let encoded = sign_encoded(params.clone(), AppCredential::TV);
    assert_eq!(
        encoded.get("appkey").map(String::as_str),
        Some(AppCredential::TV.appkey)
    );
    let expected_enc_input = format!(
        "a=1&appkey={}&q=hello%20world{}",
        AppCredential::TV.appkey,
        AppCredential::TV.appsec
    );
    let expected_enc_sign = hex::encode(Md5::digest(expected_enc_input.as_bytes()));
    assert_eq!(
        encoded.get("sign").map(String::as_str),
        Some(expected_enc_sign.as_str())
    );

    let raw = sign_raw(params, AppCredential::ANDROID64);
    let expected_raw_input = format!(
        "a=1&appkey={}&q=hello world{}",
        AppCredential::ANDROID64.appkey,
        AppCredential::ANDROID64.appsec
    );
    let expected_raw_sign = hex::encode(Md5::digest(expected_raw_input.as_bytes()));
    assert_eq!(
        raw.get("sign").map(String::as_str),
        Some(expected_raw_sign.as_str())
    );
    assert_ne!(encoded.get("sign"), raw.get("sign"));
}

#[tokio::test]
async fn file_cipher_store_roundtrip_and_preserves_corrupted_vault() {
    let dir = temp_store_dir("vault");
    let master_key = [0x42u8; 32];
    let store = Arc::new(FileCipherSessionStore::new(dir.clone(), master_key));
    let manager = SessionManager::new(store.clone());

    let (acct_a, jar_a) = make_account(1001, "sess_a_secret", "jct_a", "Alice");
    let key_a = acct_a.storage_key.clone();
    manager
        .upsert_and_activate(acct_a.clone(), jar_a)
        .await
        .expect("upsert account A");
    let bound_buvid = manager.buvid3_for(&key_a).await.expect("auto-bound buvid3");

    let wbi = WbiKeys {
        img_key: "img123".to_string(),
        sub_key: "sub456".to_string(),
        expires_at_ms: 9_999_999_999_999,
    };
    store.save_wbi_cache(&wbi).await.expect("save wbi cache");

    // Reload from encrypted files into a fresh SessionManager.
    let reloaded_manager = SessionManager::new(store.clone());
    reloaded_manager.load().await.expect("reload vault");
    assert_eq!(
        reloaded_manager.active_session().await.as_ref().map(|a| a.mid),
        Some(1001)
    );
    assert_eq!(
        reloaded_manager.buvid3_for(&key_a).await.as_deref(),
        Some(bound_buvid.as_str())
    );
    assert_eq!(store.load_wbi_cache().await.expect("load wbi"), Some(wbi));

    // Path traversal storage keys are rejected.
    assert!(matches!(
        store.load_cookie_jar("../escape").await,
        Err(StoreError::InvalidKey(_))
    ));

    // Wrong master key must fail with DecryptionFailed without modifying vault.enc.
    let vault_path = dir.join("vault.enc");
    let original_bytes = tokio::fs::read(&vault_path).await.expect("read vault.enc");
    let wrong_store = Arc::new(FileCipherSessionStore::new(dir.clone(), [0x99u8; 32]));
    let wrong_manager = SessionManager::new(wrong_store);
    assert!(matches!(
        wrong_manager.load().await,
        Err(StoreError::DecryptionFailed(_))
    ));
    assert_eq!(
        tokio::fs::read(&vault_path).await.expect("vault still intact"),
        original_bytes
    );

    // Flipping a ciphertext byte must return DecryptionFailed and preserve exact bytes on disk.
    let mut corrupted = original_bytes.clone();
    let last_idx = corrupted.len() - 1;
    corrupted[last_idx] ^= 0xFF;
    tokio::fs::write(&vault_path, &corrupted)
        .await
        .expect("write corrupted vault");
    let corrupt_manager = SessionManager::new(store.clone());
    assert!(matches!(
        corrupt_manager.load().await,
        Err(StoreError::DecryptionFailed(_))
    ));
    assert_eq!(
        tokio::fs::read(&vault_path).await.expect("corrupted vault preserved"),
        corrupted
    );

    // Truncated payload must return DecryptionFailed and preserve file.
    let truncated = vec![1u8, 2, 3, 4];
    tokio::fs::write(&vault_path, &truncated)
        .await
        .expect("write truncated vault");
    assert!(matches!(
        store.load_vault().await,
        Err(StoreError::DecryptionFailed(_))
    ));
    assert_eq!(
        tokio::fs::read(&vault_path).await.expect("truncated vault preserved"),
        truncated
    );

    let _ = tokio::fs::remove_dir_all(&dir).await;
}

#[tokio::test]
async fn delayed_set_cookie_stays_isolated_to_frozen_account() {
    let store = Arc::new(MemorySessionStore::new());
    let manager = SessionManager::new(store);

    let (acct_a, jar_a) = make_account(1001, "sess_a", "jct_a", "Alice");
    let (acct_b, jar_b) = make_account(2002, "sess_b", "jct_b", "Bob");
    let key_a = acct_a.storage_key.clone();
    let key_b = acct_b.storage_key.clone();

    manager
        .upsert_and_activate(acct_a, jar_a)
        .await
        .expect("add A");
    let frozen_a = manager.freeze_session_for(AccountPurpose::Main).await;
    assert_eq!(frozen_a.storage_key.as_deref(), Some(key_a.as_str()));

    // Switch active account to B while A's request is still in flight.
    manager
        .upsert_and_activate(acct_b, jar_b)
        .await
        .expect("add B");
    assert_eq!(manager.active_storage_key().await.as_deref(), Some(key_b.as_str()));

    // Apply delayed Set-Cookie intended for frozen_a.
    manager
        .apply_set_cookie_to_frozen(
            &frozen_a,
            &[
                "SESSDATA=rotated_a; Path=/; HttpOnly".to_string(),
                "bili_jct=rotated_jct_a; Path=/".to_string(),
            ],
        )
        .await
        .expect("apply delayed cookie");

    let updated_a = manager.account_cookie_jar(&key_a).await.expect("jar A");
    let intact_b = manager.account_cookie_jar(&key_b).await.expect("jar B");
    assert_eq!(updated_a.get("SESSDATA").map(String::as_str), Some("rotated_a"));
    assert_eq!(
        updated_a.get("bili_jct").map(String::as_str),
        Some("rotated_jct_a")
    );
    assert_eq!(intact_b.get("SESSDATA").map(String::as_str), Some("sess_b"));
    assert_eq!(intact_b.get("bili_jct").map(String::as_str), Some("jct_b"));

    // Logging out A before another delayed cookie arrives must not resurrect A or leak to B.
    manager.switch_active(&key_a).await.expect("switch to A");
    manager.logout_active().await.expect("logout A");
    assert_eq!(manager.active_storage_key().await.as_deref(), Some(key_b.as_str()));
    manager
        .apply_set_cookie_to_frozen(
            &frozen_a,
            &["SESSDATA=zombie_a; Path=/".to_string()],
        )
        .await
        .expect("drop zombie cookie");
    assert!(manager.account_cookie_jar(&key_a).await.is_none());
    let final_b = manager.account_cookie_jar(&key_b).await.expect("jar B intact");
    assert_eq!(final_b.get("SESSDATA").map(String::as_str), Some("sess_b"));
}

#[tokio::test]
async fn purpose_routing_watch_history_rewrite_and_wuzhi_once() {
    let api_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/x/v2/history/report"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0 })))
        .expect(1)
        .mount(&api_server)
        .await;

    let store = Arc::new(MemorySessionStore::new());
    let manager = SessionManager::new(store);
    let (acct_a, jar_a) = make_account(1001, "sess_a", "jct_a", "Alice");
    let (acct_b, jar_b) = make_account(2002, "sess_b", "jct_b", "Bob");
    let key_a = acct_a.storage_key.clone();
    let key_b = acct_b.storage_key.clone();
    manager.upsert_and_activate(acct_a, jar_a).await.unwrap();
    manager.upsert_and_activate(acct_b, jar_b).await.unwrap();
    manager.switch_active(&key_a).await.unwrap();

    manager
        .set_purpose_route(AccountPurpose::WatchHistory, Some(key_b.clone()))
        .await
        .unwrap();

    // Unit check watch history form rewrite helper directly.
    let jar_b_loaded = manager.account_cookie_jar(&key_b).await.unwrap();
    let mut sample_form = vec![
        ("aid".to_string(), "42".to_string()),
        ("csrf".to_string(), "stale_a".to_string()),
        ("csrf_token".to_string(), "stale_a".to_string()),
        ("mid".to_string(), "1001".to_string()),
    ];
    rewrite_watch_history_form(&mut sample_form, &jar_b_loaded, 2002);
    let sample_map: BTreeMap<_, _> = sample_form.into_iter().collect();
    assert_eq!(sample_map.get("csrf").map(String::as_str), Some("jct_b"));
    assert_eq!(
        sample_map.get("csrf_token").map(String::as_str),
        Some("jct_b")
    );
    assert_eq!(sample_map.get("mid").map(String::as_str), Some("2002"));

    let config = BiliHttpClientConfig::with_bases(
        api_server.uri(),
        api_server.uri(),
        api_server.uri(),
        api_server.uri(),
    );
    let http = BiliHttpClient::new_with_config(manager.clone(), config).unwrap();
    let form = vec![
        ("aid".to_string(), "99".to_string()),
        ("csrf".to_string(), "stale_a".to_string()),
        ("csrf_token".to_string(), "stale_a".to_string()),
        ("mid".to_string(), "1001".to_string()),
    ];
    let (_, frozen) = http
        .post_form_for_purpose(
            &format!("{}/x/v2/history/report", api_server.uri()),
            AccountPurpose::WatchHistory,
            RequestHeaderProfile::WebApi,
            form,
            true,
        )
        .await
        .unwrap();
    assert_eq!(frozen.storage_key.as_deref(), Some(key_b.as_str()));

    let requests = api_server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 1);
    let cookie_hdr = requests[0]
        .headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(cookie_hdr.contains("SESSDATA=sess_b"));
    assert!(!cookie_hdr.contains("sess_a"));
    let parsed_form: BTreeMap<String, String> = url::form_urlencoded::parse(&requests[0].body)
        .into_owned()
        .collect();
    assert_eq!(parsed_form.get("csrf").map(String::as_str), Some("jct_b"));
    assert_eq!(
        parsed_form.get("csrf_token").map(String::as_str),
        Some("jct_b")
    );
    assert_eq!(parsed_form.get("mid").map(String::as_str), Some("2002"));

    assert!(manager.mark_wuzhi_activated(&key_a));
    assert!(!manager.mark_wuzhi_activated(&key_a));
    assert!(manager.mark_wuzhi_activated(&key_b));
}

#[tokio::test]
async fn aurora_eid_playurl_headers_and_non_bilibili_isolation() {
    let mid = 123_456u64;
    let key = b"ad1va46a7lza";
    let xored: Vec<u8> = mid
        .to_string()
        .bytes()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect();
    let expected_eid = STANDARD_NO_PAD.encode(xored);
    assert_eq!(compute_aurora_eid(mid), expected_eid);

    let api_server = MockServer::start().await;
    let external_server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/play"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0 })))
        .mount(&api_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/redirect"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("location", format!("{}/leak", external_server.uri()).as_str()),
        )
        .mount(&api_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/explicit"))
        .respond_with(
            ResponseTemplate::new(200)
                .append_header("set-cookie", "SESSDATA=should_not_persist; Path=/")
                .set_body_json(json!({ "code": 0 })),
        )
        .mount(&api_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/guest"))
        .respond_with(
            ResponseTemplate::new(200)
                .append_header("set-cookie", "buvid3=SERVER_OVERRIDE; Path=/")
                .set_body_json(json!({ "code": 0 })),
        )
        .mount(&api_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/leak"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(b"ok".to_vec(), "text/plain"))
        .mount(&external_server)
        .await;

    let store = Arc::new(MemorySessionStore::new());
    let manager = SessionManager::new(store);
    let (acct, jar) = make_account(mid, "sess_play", "jct_play", "Player");
    let key_acct = acct.storage_key.clone();
    manager.upsert_and_activate(acct, jar).await.unwrap();

    let config = BiliHttpClientConfig::with_bases(
        api_server.uri(),
        api_server.uri(),
        api_server.uri(),
        api_server.uri(),
    );
    let http = BiliHttpClient::new_with_config(manager.clone(), config).unwrap();

    let _ = http
        .get_json_for_purpose(
            &format!("{}/play", api_server.uri()),
            AccountPurpose::Playback,
            RequestHeaderProfile::PlayUrl,
        )
        .await
        .unwrap();

    let api_reqs = api_server.received_requests().await.unwrap();
    let play_req = &api_reqs[0];
    assert_eq!(
        play_req.headers.get("user-agent").and_then(|v| v.to_str().ok()),
        Some(DART_PLAYURL_UA)
    );
    assert_eq!(
        play_req.headers.get("app-key").and_then(|v| v.to_str().ok()),
        Some(APP_KEY_ANDROID64)
    );
    assert_eq!(
        play_req
            .headers
            .get("x-bili-aurora-zone")
            .and_then(|v| v.to_str().ok()),
        Some(AURORA_ZONE_SH001)
    );
    assert_eq!(
        play_req.headers.get("x-bili-mid").and_then(|v| v.to_str().ok()),
        Some("123456")
    );
    assert_eq!(
        play_req
            .headers
            .get("x-bili-aurora-eid")
            .and_then(|v| v.to_str().ok()),
        Some(expected_eid.as_str())
    );

    // Direct request and redirected request to non-Bilibili origin must carry zero sensitive headers.
    let _ = http
        .send_for_purpose(
            Method::GET,
            &format!("{}/leak", external_server.uri()),
            AccountPurpose::Playback,
            RequestHeaderProfile::PlayUrl,
            None,
            false,
        )
        .await
        .unwrap();
    let _ = http
        .send_for_purpose(
            Method::GET,
            &format!("{}/redirect", api_server.uri()),
            AccountPurpose::Playback,
            RequestHeaderProfile::PlayUrl,
            None,
            false,
        )
        .await
        .unwrap();

    let ext_reqs = external_server.received_requests().await.unwrap();
    assert_eq!(ext_reqs.len(), 2);
    for req in &ext_reqs {
        assert!(req.headers.get("cookie").is_none());
        assert!(req.headers.get("referer").is_none());
        assert!(req.headers.get("origin").is_none());
        assert!(req.headers.get("x-bili-mid").is_none());
        assert!(req.headers.get("x-bili-aurora-eid").is_none());
        assert!(req.headers.get("app-key").is_none());
        assert!(req.headers.get("x-bili-aurora-zone").is_none());
    }

    // Explicit cookie request must never overwrite active account jar.
    let mut explicit = CookieMap::new();
    explicit.insert("SESSDATA".to_string(), "probe_only".to_string());
    let _ = http
        .execute_with_explicit_cookie(
            Method::GET,
            &format!("{}/explicit", api_server.uri()),
            &explicit,
            None,
            RequestHeaderProfile::WebApi,
        )
        .await
        .unwrap();
    let jar_after_explicit = manager.account_cookie_jar(&key_acct).await.unwrap();
    assert_eq!(
        jar_after_explicit.get("SESSDATA").map(String::as_str),
        Some("sess_play")
    );

    // Guest GET sends only an ephemeral buvid3 and never touches active session cookies.
    let _ = http
        .guest_get(
            &format!("{}/guest", api_server.uri()),
            RequestHeaderProfile::WebApi,
        )
        .await
        .unwrap();
    let all_api_reqs = api_server.received_requests().await.unwrap();
    let guest_req = all_api_reqs
        .iter()
        .find(|r| r.url.path() == "/guest")
        .expect("guest request recorded");
    let guest_cookie = guest_req
        .headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(guest_cookie.starts_with("buvid3="));
    assert!(!guest_cookie.contains("SESSDATA"));
    let jar_after_guest = manager.account_cookie_jar(&key_acct).await.unwrap();
    assert_eq!(
        jar_after_guest.get("SESSDATA").map(String::as_str),
        Some("sess_play")
    );
    assert_ne!(
        jar_after_guest.get("buvid3").map(String::as_str),
        Some("SERVER_OVERRIDE")
    );
}
