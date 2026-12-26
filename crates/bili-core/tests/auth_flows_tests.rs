use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bili_core::auth::{parse_login_cookie_header, AppCredential, AuthService, QrPollState};
use bili_core::http::{BiliHttpClient, BiliHttpClientConfig};
use bili_core::session::{
    storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession, CookieMap,
    MemorySessionStore, SessionManager,
};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn make_auth_service(server: &MockServer) -> (AuthService, SessionManager) {
    let store = Arc::new(MemorySessionStore::new());
    let sessions = SessionManager::new(store);
    let config = BiliHttpClientConfig::with_bases(
        server.uri(),
        server.uri(),
        server.uri(),
        server.uri(),
    );
    let http = BiliHttpClient::new_with_config(sessions.clone(), config).unwrap();
    (AuthService::new(http), sessions)
}

#[tokio::test]
async fn tv_qr_flow_handles_states_and_activates_session() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/auth_code"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "url": "https://passport.bilibili.com/x/passport-tv-login/h5/qrcode/auth?auth_code=tv_code_1",
                "auth_code": "tv_code_1"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 86039, "message": "waiting" })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 86090, "message": "scanned" })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 86038, "message": "expired" })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/passport-tv-login/qrcode/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "token_info": {
                    "mid": 5566,
                    "access_token": "tv_access_1",
                    "refresh_token": "tv_refresh_1"
                },
                "cookie_info": {
                    "cookies": [
                        { "name": "SESSDATA", "value": "tv_sess_1" },
                        { "name": "bili_jct", "value": "tv_jct_1" },
                        { "name": "DedeUserID", "value": "5566" }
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
            "data": { "isLogin": true, "mid": 5566, "uname": "LanTV", "face": "https://i0.hdslb.com/face.jpg" }
        })))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    let challenge = auth.request_tv_qr().await.expect("request tv qr");
    assert_eq!(challenge.token, "tv_code_1");

    let reqs = server.received_requests().await.unwrap();
    let form: BTreeMap<String, String> = url::form_urlencoded::parse(&reqs[0].body)
        .into_owned()
        .collect();
    assert_eq!(
        form.get("appkey").map(String::as_str),
        Some(AppCredential::TV.appkey)
    );
    assert!(form.get("sign").is_some_and(|s| s.len() == 32));

    assert_eq!(auth.poll_tv_qr("tv_code_1").await.unwrap(), QrPollState::Waiting);
    assert_eq!(
        auth.poll_tv_qr("tv_code_1").await.unwrap(),
        QrPollState::ScannedUnconfirmed
    );
    assert_eq!(auth.poll_tv_qr("tv_code_1").await.unwrap(), QrPollState::Expired);
    match auth.poll_tv_qr("tv_code_1").await.unwrap() {
        QrPollState::Confirmed(session) => {
            assert_eq!(session.mid, 5566);
            assert_eq!(session.uname, "LanTV");
            assert_eq!(session.access_token.as_deref(), Some("tv_access_1"));
            assert_eq!(session.refresh_token.as_deref(), Some("tv_refresh_1"));
            assert_eq!(session.access_token_platform, Some(AccessTokenPlatform::Tv));
        }
        other => panic!("expected Confirmed, got {other:?}"),
    }
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(5566));
}

#[tokio::test]
async fn web_qr_flow_handles_states_set_cookie_and_url_fallback() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/qrcode/generate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "url": "https://passport.bilibili.com/h5-app/passport/login/scan?qrcode_key=web_key_1", "qrcode_key": "web_key_1" }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/qrcode/poll"))
        .and(query_param("qrcode_key", "web_key_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "data": { "code": 86101 } })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/qrcode/poll"))
        .and(query_param("qrcode_key", "web_key_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "data": { "code": 86090 } })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/qrcode/poll"))
        .and(query_param("qrcode_key", "web_key_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "data": { "code": 86038 } })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/passport-login/web/qrcode/poll"))
        .and(query_param("qrcode_key", "web_key_1"))
        .respond_with(
            ResponseTemplate::new(200)
                .append_header("set-cookie", "SESSDATA=web_sess_1; Path=/; HttpOnly")
                .set_body_json(json!({
                    "code": 0,
                    "data": {
                        "code": 0,
                        "url": "https://passport.biligame.com/x/passport-login/web/crossDomain?DedeUserID=7788&bili_jct=web_jct_1",
                        "refresh_token": "web_refresh_1"
                    }
                })),
        )
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    let challenge = auth.request_web_qr().await.unwrap();
    assert_eq!(challenge.token, "web_key_1");

    assert_eq!(auth.poll_web_qr("web_key_1").await.unwrap(), QrPollState::Waiting);
    assert_eq!(
        auth.poll_web_qr("web_key_1").await.unwrap(),
        QrPollState::ScannedUnconfirmed
    );
    assert_eq!(auth.poll_web_qr("web_key_1").await.unwrap(), QrPollState::Expired);
    match auth.poll_web_qr("web_key_1").await.unwrap() {
        QrPollState::Confirmed(session) => {
            assert_eq!(session.mid, 7788);
            assert_eq!(session.sess_data, "web_sess_1");
            assert_eq!(session.bili_jct, "web_jct_1");
            assert_eq!(session.web_refresh_token.as_deref(), Some("web_refresh_1"));
            assert_eq!(session.access_token_platform, None);
        }
        other => panic!("expected Confirmed, got {other:?}"),
    }
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(7788));
}

#[tokio::test]
async fn cookie_import_validates_injection_and_preserves_active_on_failure() {
    let parsed = parse_login_cookie_header("Cookie: SESSDATA=abc%2Cdef; bili_jct=jct1; DedeUserID=12")
        .expect("valid Cookie prefix");
    assert_eq!(parsed.get("SESSDATA").map(String::as_str), Some("abc%2Cdef"));
    assert_eq!(parsed.get("bili_jct").map(String::as_str), Some("jct1"));

    let from_set =
        parse_login_cookie_header("Set-Cookie: SESSDATA=xyz123; Path=/; HttpOnly; Secure; SameSite=Lax")
            .expect("valid Set-Cookie prefix");
    assert_eq!(from_set.get("SESSDATA").map(String::as_str), Some("xyz123"));

    for bad in [
        "",
        "bili_jct=only_csrf",
        "SESSDATA=",
        "SESSDATA=abc\r\nX-Injected: 1",
        "SESSDATA=abc\nfoo=bar",
        "SESSDATA=abc\"def",
        "SESSDATA=abc\\def",
        "SESSDATA=has space",
        "SESSDATA=非ascii",
        "SESSDATA=bad\x01ctrl",
        "Cookie: SESSDATA=abc; malformed_pair",
    ] {
        assert!(parse_login_cookie_header(bad).is_err(), "expected error for {bad:?}");
    }

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": false }
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "isLogin": true, "mid": 3003, "uname": "Imported", "face": "" }
        })))
        .mount(&server)
        .await;

    let (auth, sessions) = make_auth_service(&server);
    let existing = AccountCookieSession {
        storage_key: storage_key_for_sessdata("existing_sess"),
        mid: 1001,
        uname: "Existing".to_string(),
        face: String::new(),
        sess_data: "existing_sess".to_string(),
        bili_jct: "existing_jct".to_string(),
        dede_user_id: "1001".to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1,
    };
    let mut existing_jar = CookieMap::new();
    existing_jar.insert("SESSDATA".to_string(), "existing_sess".to_string());
    sessions
        .upsert_and_activate(existing, existing_jar)
        .await
        .unwrap();

    // Failed import must leave existing account untouched.
    assert!(auth.import_cookie("SESSDATA=bad_login; bili_jct=x").await.is_err());
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(1001));

    // Successful import switches active account cleanly.
    let imported = auth
        .import_cookie("SESSDATA=good_login; bili_jct=good_jct; DedeUserID=3003")
        .await
        .expect("import succeeds");
    assert_eq!(imported.mid, 3003);
    assert_eq!(imported.uname, "Imported");
    assert_eq!(sessions.active_session().await.map(|s| s.mid), Some(3003));
}

#[tokio::test]
async fn tv_token_refresh_only_for_tv_and_aborts_on_switch_and_sync_drops_stale() {
    let server = MockServer::start().await;
    let (auth, sessions) = make_auth_service(&server);

    // Non-TV web session must skip refresh without hitting passport server.
    let web_session = AccountCookieSession {
        storage_key: storage_key_for_sessdata("web_only"),
        mid: 10,
        uname: "Web".to_string(),
        face: String::new(),
        sess_data: "web_only".to_string(),
        bili_jct: "wjct".to_string(),
        dede_user_id: "10".to_string(),
        access_token: Some("tok".to_string()),
        refresh_token: Some("rtok".to_string()),
        access_token_platform: None,
        web_refresh_token: Some("wrt".to_string()),
        updated_at_ms: 1,
    };
    let key_web = web_session.storage_key.clone();
    sessions
        .upsert_and_activate(web_session, CookieMap::new())
        .await
        .unwrap();
    assert_eq!(auth.refresh_tv_token().await.unwrap(), None);
    assert!(server.received_requests().await.unwrap().is_empty());

    // TV session refreshes cleanly when identity stays unchanged.
    Mock::given(method("POST"))
        .and(path("/api/v2/oauth2/refresh_token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(120))
                .set_body_json(json!({
                    "code": 0,
                    "data": {
                        "token_info": {
                            "access_token": "tv_access_new",
                            "refresh_token": "tv_refresh_new"
                        }
                    }
                })),
        )
        .mount(&server)
        .await;

    let tv_session = AccountCookieSession {
        storage_key: storage_key_for_sessdata("tv_sess"),
        mid: 20,
        uname: "TvUser".to_string(),
        face: String::new(),
        sess_data: "tv_sess".to_string(),
        bili_jct: "tjct".to_string(),
        dede_user_id: "20".to_string(),
        access_token: Some("tv_access_old".to_string()),
        refresh_token: Some("tv_refresh_old".to_string()),
        access_token_platform: Some(AccessTokenPlatform::Tv),
        web_refresh_token: None,
        updated_at_ms: 1,
    };
    let key_tv = tv_session.storage_key.clone();
    sessions
        .upsert_and_activate(tv_session, CookieMap::new())
        .await
        .unwrap();

    // Switch away to key_web mid-flight; refresh must abort without mutating either account.
    let auth_clone = auth.clone();
    let sessions_clone = sessions.clone();
    let key_web_clone = key_web.clone();
    let refresh_task = tokio::spawn(async move { auth_clone.refresh_tv_token().await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    sessions_clone.switch_active(&key_web_clone).await.unwrap();
    let aborted = refresh_task.await.unwrap().unwrap();
    assert_eq!(aborted, None);

    sessions.switch_active(&key_tv).await.unwrap();
    assert_eq!(
        sessions.active_session().await.and_then(|s| s.access_token),
        Some("tv_access_old".to_string())
    );

    // Refresh without switching commits new tokens.
    let refreshed = auth.refresh_tv_token().await.unwrap().expect("refreshed");
    assert_eq!(refreshed.access_token.as_deref(), Some("tv_access_new"));
    assert_eq!(refreshed.refresh_token.as_deref(), Some("tv_refresh_new"));

    // sync_current_account_session drops stale response on generation change (even A -> B -> A).
    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(120))
                .set_body_json(json!({
                    "code": 0,
                    "data": { "isLogin": true, "mid": 20, "uname": "StaleName", "face": "" }
                })),
        )
        .mount(&server)
        .await;

    let auth_sync = auth.clone();
    let sync_task = tokio::spawn(async move { auth_sync.sync_current_account_session().await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    sessions.switch_active(&key_web).await.unwrap();
    sessions.switch_active(&key_tv).await.unwrap();
    let sync_result = sync_task.await.unwrap().unwrap();
    assert_eq!(sync_result, None);
    assert_eq!(
        sessions.active_session().await.map(|s| s.uname),
        Some("TvUser".to_string())
    );
}
