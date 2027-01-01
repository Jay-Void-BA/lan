// Offline unit & wiremock tests for Slice 9 runtime & Slice 10 power features.
// SPDX-License-Identifier: GPL-3.0-only

use bili_core::features::{
    build_dlna_set_uri_soap, build_ssdp_msearch_packet, decrypt_webdav_backup,
    encrypt_webdav_backup, feature_capability_matrix, find_skip_target, map_gamepad_button,
    parse_sponsor_segments, parse_ssdp_response, AiSummaryClient, GamepadAction, GamepadButton,
    SponsorCategory,
};
use bili_core::media::backend::PlatformOs;
use bili_core::media::slice9_runtime::{
    compute_reconnect_backoff_ms, describe_native_surface_plan, resolve_player_layout,
    route_scanned_qr, LiveWsAction, LiveWsConnState, LiveWsRunner, PipController, PipState,
    QrRouteTarget, LANDSCAPE_RIGHT_DRAWER_DP, LIVE_HEARTBEAT_INTERVAL_MS,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn slice9_live_ws_runner_heartbeat_and_backoff() {
    let mut runner = LiveWsRunner::new(22014888, vec![("h1".into(), 2245), ("h2".into(), 2245)]);
    assert!(matches!(runner.begin_connect(), LiveWsAction::Reconnect { host, .. } if host == "h1"));
    assert_eq!(runner.on_socket_open(), LiveWsAction::SendAuth { room_id: 22014888 });
    assert_eq!(runner.on_auth_accepted(1_000), LiveWsAction::SendHeartbeat);
    assert_eq!(runner.tick(1_000 + LIVE_HEARTBEAT_INTERVAL_MS - 1), LiveWsAction::None);
    assert_eq!(runner.tick(1_000 + LIVE_HEARTBEAT_INTERVAL_MS), LiveWsAction::SendHeartbeat);
    runner.on_frame_received();
    assert_eq!(runner.received_frames, 1);

    runner.on_disconnect(50_000);
    assert!(matches!(runner.state, LiveWsConnState::BackoffWait { attempt: 1, .. }));
    assert_eq!(runner.current_host().0, "h2");
    assert_eq!(compute_reconnect_backoff_ms(1), 1_000);
    assert_eq!(compute_reconnect_backoff_ms(10), 30_000);
}

#[test]
fn slice9_landscape_layout_pip_qr_and_native_plan() {
    let port = resolve_player_layout(390.0, 844.0, 0.0, 0.0);
    assert!(!port.is_landscape && port.show_portrait_tabs && port.drawer_width == 0.0);

    let land = resolve_player_layout(844.0, 390.0, 44.0, 34.0);
    assert!(land.is_landscape && land.show_landscape_danmaku_controls);
    assert_eq!(land.drawer_width, LANDSCAPE_RIGHT_DRAWER_DP);

    let mut pip = PipController::default();
    pip.set_video_size(1920, 1080);
    assert!(pip.enter());
    assert_eq!(pip.state, PipState::Active);
    pip.begin_restore();
    pip.finish_restore();
    assert_eq!(pip.state, PipState::Idle);

    assert!(matches!(
        route_scanned_qr("https://passport.bilibili.com/h5-app/passport/login/scan?qrcode_key=abc"),
        QrRouteTarget::BilibiliLoginQr { .. }
    ));
    assert_eq!(
        route_scanned_qr("https://www.bilibili.com/video/BV1LanTest123"),
        QrRouteTarget::VideoBvid("BV1LanTest123".to_string())
    );
    assert_eq!(
        route_scanned_qr("https://live.bilibili.com/22014888"),
        QrRouteTarget::LiveRoom(22014888)
    );
    assert_eq!(
        route_scanned_qr("https://space.bilibili.com/10248096"),
        QrRouteTarget::UserSpace(10248096)
    );

    let android = describe_native_surface_plan(PlatformOs::Android);
    let ios = describe_native_surface_plan(PlatformOs::Ios);
    assert!(android.video_decoder.contains("AMediaCodec"));
    assert!(ios.texture_bridge.contains("CVMetalTextureCache"));
}

#[tokio::test]
async fn slice10_sponsorblock_ai_summary_webdav_dlna_gamepad() {
    let segs = parse_sponsor_segments(&json!([
        { "UUID": "u1", "category": "sponsor", "segment": [10.0, 45.5] },
        { "UUID": "u2", "category": "intro", "segment": [0.0, 5.0] }
    ]));
    assert_eq!(segs.len(), 2);
    assert_eq!(
        find_skip_target(&segs, &[SponsorCategory::Sponsor], 20.0).unwrap().uuid,
        "u1"
    );
    assert!(find_skip_target(&segs, &[SponsorCategory::Intro], 20.0).is_none());

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/view/conclusion/get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "model_result": {
                    "summary": "总结内容",
                    "outline": [{ "part_outline": [{ "timestamp": 12, "content": "要点一" }] }]
                }
            }
        })))
        .mount(&server)
        .await;
    let ai = AiSummaryClient::with_api_base(server.uri()).unwrap();
    let res = ai.fetch_summary(None, "BV1Sum", 1, 2).await.unwrap().unwrap();
    assert_eq!(res.summary, "总结内容");
    assert_eq!(res.points[0].timestamp_secs, 12);

    let plain = br#"{"settings":"oled"}"#;
    let enc = encrypt_webdav_backup("secret-pass", plain).unwrap();
    assert_eq!(decrypt_webdav_backup("secret-pass", &enc).unwrap(), plain);
    assert!(decrypt_webdav_backup("wrong-pass", &enc).is_err());

    assert!(build_ssdp_msearch_packet().contains("AVTransport:1"));
    let dev = parse_ssdp_response("HTTP/1.1 200 OK\r\nLOCATION: http://192.168.1.5:8080/desc.xml\r\nST: urn:av\r\nUSN: uuid:1\r\n").unwrap();
    assert_eq!(dev.location, "http://192.168.1.5:8080/desc.xml");
    assert!(build_dlna_set_uri_soap("http://a/b?x=1&y=2", "Lan").contains("&amp;"));

    assert_eq!(map_gamepad_button(GamepadButton::SouthA), GamepadAction::TogglePlayPause);
    assert!(feature_capability_matrix(PlatformOs::Android).webdav_encrypted_backup);
    assert!(feature_capability_matrix(PlatformOs::Ios).anime4k_shader);
}
