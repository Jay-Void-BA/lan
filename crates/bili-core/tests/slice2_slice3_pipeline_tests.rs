use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bili_core::api::{
    decode_danmaku_payload, parse_danmaku_xml, to_zig_danmaku_inputs, unescape_xml_entities,
    DanmakuClient, DashStream, PlayerClient, MAX_MASK_BYTES,
};
use bili_core::auth::{QrEcLevel, QrMatrix};
use bili_core::http::{build_guest_reqwest_client, BiliHttpClient, BiliHttpClientConfig};
use bili_core::media::{
    create_platform_backend, select_best_video_stream, AndroidNdkBridgeBackend,
    IosAvPlayerBridgeBackend, LoopbackProxy, NativeDecodeConfig, PlaybackBackend,
    PlaybackSessionOrchestrator, PlaybackSessionOptions, PlaybackState, PreviewClockBackend,
    VideoCodecPreference, ZeroCopySurfaceHandle,
};
use bili_core::session::{
    storage_key_for_sessdata, AccessTokenPlatform, AccountCookieSession, AccountPurpose, CookieMap,
    MemorySessionStore, SessionManager, StoreError,
};
use bili_core::BiliError;
use lan_zig_ffi::{DanmakuEngine, DanmakuViewport, MaskDecoder, MaskFormat};
use reqwest::header::RANGE;
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = if (crc & 1) != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % MOD;
        s2 = (s2 + s1) % MOD;
    }
    (s2 << 16) | s1
}

fn write_stored_deflate(payload: &[u8], out: &mut Vec<u8>) {
    if payload.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
        return;
    }
    let chunks: Vec<&[u8]> = payload.chunks(65535).collect();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_final = u8::from(idx + 1 == chunks.len());
        let len = chunk.len() as u16;
        out.push(is_final);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
}

fn raw_deflate_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_stored_deflate(payload, &mut out);
    out
}

fn zlib_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    write_stored_deflate(payload, &mut out);
    out.extend_from_slice(&adler32(payload).to_be_bytes());
    out
}

fn gzip_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF];
    write_stored_deflate(payload, &mut out);
    out.extend_from_slice(&crc32_ieee(payload).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out
}

fn build_webmask(svg_payload: &[u8], time_ms: u32) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(12 + svg_payload.len());
    chunk.extend_from_slice(&(svg_payload.len() as u32).to_be_bytes());
    chunk.extend_from_slice(&0u32.to_be_bytes());
    chunk.extend_from_slice(&time_ms.to_be_bytes());
    chunk.extend_from_slice(svg_payload);
    let gz = gzip_stored(&chunk);

    let mut file = Vec::with_capacity(32 + gz.len());
    file.extend_from_slice(b"MASK");
    file.extend_from_slice(&1u32.to_be_bytes());
    file.extend_from_slice(&0u32.to_be_bytes());
    file.extend_from_slice(&1u32.to_be_bytes());
    file.extend_from_slice(&u64::from(time_ms).to_be_bytes());
    file.extend_from_slice(&32u64.to_be_bytes());
    file.extend_from_slice(&gz);
    file
}

fn assert_finder_at(qr: &QrMatrix, top: usize, left: usize) {
    for dr in 0..7usize {
        for dc in 0..7usize {
            let expected_dark = dr == 0
                || dr == 6
                || dc == 0
                || dc == 6
                || ((2..=4).contains(&dr) && (2..=4).contains(&dc));
            assert_eq!(
                qr.is_dark(top + dr, left + dc),
                expected_dark,
                "finder mismatch at ({}, {})",
                top + dr,
                left + dc
            );
        }
    }
}

#[test]
fn qr_matrix_encodes_real_bilibili_login_urls_with_valid_invariants() {
    let web_url =
        "https://passport.bilibili.com/h5-app/passport/login/scan?navhide=1&qrcode_key=0123456789abcdef0123456789abcdef";
    let qr1 = QrMatrix::encode_url(web_url).expect("encode web QR URL");
    let qr2 = QrMatrix::encode_url(web_url).expect("deterministic re-encode");
    assert_eq!(qr1, qr2);
    assert!((5..=7).contains(&qr1.version()));
    assert_eq!(qr1.size, 17 + 4 * qr1.version());
    assert_eq!(qr1.modules.len(), qr1.size * qr1.size);

    // Three corner 7x7 finder patterns.
    assert_finder_at(&qr1, 0, 0);
    assert_finder_at(&qr1, 0, qr1.size - 7);
    assert_finder_at(&qr1, qr1.size - 7, 0);

    // Light separators bordering the top-left finder.
    for i in 0..8usize {
        assert!(!qr1.is_dark(7, i));
        assert!(!qr1.is_dark(i, 7));
    }

    // Alternating timing patterns along row 6 and column 6.
    for i in 8..(qr1.size - 8) {
        assert_eq!(qr1.is_dark(6, i), i.is_multiple_of(2));
        assert_eq!(qr1.is_dark(i, 6), i.is_multiple_of(2));
    }

    // Fixed dark module at (size - 8, 8).
    assert!(qr1.is_dark(qr1.size - 8, 8));

    // Long URL (> V10-M 213 bytes) falls back cleanly to V10-L (up to 271 bytes).
    let long_url = format!(
        "https://passport.bilibili.com/x/passport-tv-login/h5/qrcode/auth?auth_code={}",
        "a".repeat(165)
    );
    assert!(long_url.len() > 213 && long_url.len() <= 271);
    let long_qr = QrMatrix::encode_url(&long_url).expect("encode long URL via EC-L fallback");
    assert_eq!(long_qr.version(), 10);
    assert_eq!(long_qr.size, 57);
    assert!(QrMatrix::encode_with_ec(long_url.as_bytes(), QrEcLevel::M).is_err());

    // Empty and oversized inputs return QrEncode errors.
    assert!(matches!(QrMatrix::encode_url(""), Err(BiliError::QrEncode(_))));
    let too_long = "x".repeat(300);
    assert!(matches!(
        QrMatrix::encode_url(&too_long),
        Err(BiliError::QrEncode(_))
    ));
}

#[tokio::test]
async fn session_manager_summaries_switch_assign_and_remove_by_mid() {
    let store = Arc::new(MemorySessionStore::new());
    let manager = SessionManager::new(store);

    let web_acct = AccountCookieSession {
        storage_key: storage_key_for_sessdata("sess_web"),
        mid: 1001,
        uname: "WebUser".to_string(),
        face: String::new(),
        sess_data: "sess_web".to_string(),
        bili_jct: "jct_web".to_string(),
        dede_user_id: "1001".to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: Some("wrt".to_string()),
        updated_at_ms: 1,
    };
    let tv_acct = AccountCookieSession {
        storage_key: storage_key_for_sessdata("sess_tv"),
        mid: 2002,
        uname: "TvUser".to_string(),
        face: String::new(),
        sess_data: "sess_tv".to_string(),
        bili_jct: "jct_tv".to_string(),
        dede_user_id: "2002".to_string(),
        access_token: Some("at".to_string()),
        refresh_token: Some("rt".to_string()),
        access_token_platform: Some(AccessTokenPlatform::Tv),
        web_refresh_token: None,
        updated_at_ms: 2,
    };

    manager
        .upsert_and_activate(web_acct, CookieMap::new())
        .await
        .unwrap();
    manager
        .upsert_and_activate(tv_acct, CookieMap::new())
        .await
        .unwrap();

    manager
        .assign_purpose(AccountPurpose::Playback, Some(2002))
        .await
        .unwrap();
    manager
        .assign_purpose(AccountPurpose::WatchHistory, Some(1001))
        .await
        .unwrap();

    let summaries = manager.export_summaries().await;
    assert_eq!(summaries.len(), 2);
    assert_eq!(summaries[0].mid, 2002);
    assert!(summaries[0].is_active);
    assert!(summaries[0].is_tv);
    assert_eq!(summaries[0].purposes, vec![AccountPurpose::Playback]);
    assert_eq!(summaries[1].mid, 1001);
    assert!(!summaries[1].is_active);
    assert!(!summaries[1].is_tv);
    assert_eq!(summaries[1].purposes, vec![AccountPurpose::WatchHistory]);

    let switched = manager.switch_active_mid(1001).await.unwrap();
    assert_eq!(switched.mid, Some(1001));
    assert!(manager.export_summaries().await[0].mid == 1001);

    let after_remove = manager.remove_account(1001).await.unwrap();
    assert_eq!(after_remove.mid, Some(2002));
    let remaining = manager.export_summaries().await;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].mid, 2002);
    assert!(remaining[0].is_active);

    assert!(matches!(
        manager.remove_account(9999).await,
        Err(StoreError::InvalidKey(_))
    ));
}

#[tokio::test]
async fn danmaku_xml_deflate_zig_engine_and_mask_pipeline() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?><i>
        <d p="1.500,5,25,16711680,1700000001,0,abc,202,8">Top &lt;hi&gt; &amp; &quot;ok&quot; &#65; &#x4E2D;</d>
        <d p="0.500,1,25,16777215,1700000000,0,def,101,6">Hello 岚</d>
    </i>"#;
    assert_eq!(unescape_xml_entities("&apos;ok&apos; &amp; &#x41;"), "'ok' & A");

    // Plain XML, raw deflate, zlib, and gzip all decode to identical bytes.
    assert_eq!(decode_danmaku_payload(xml.as_bytes()).unwrap(), xml.as_bytes());
    assert_eq!(
        decode_danmaku_payload(&raw_deflate_stored(xml.as_bytes())).unwrap(),
        xml.as_bytes()
    );
    assert_eq!(
        decode_danmaku_payload(&zlib_stored(xml.as_bytes())).unwrap(),
        xml.as_bytes()
    );
    assert_eq!(
        decode_danmaku_payload(&gzip_stored(xml.as_bytes())).unwrap(),
        xml.as_bytes()
    );

    let parsed = parse_danmaku_xml(xml);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].id, 101);
    assert_eq!(parsed[0].time_ms, 500);
    assert_eq!(parsed[0].text, "Hello 岚");
    assert_eq!(parsed[1].id, 202);
    assert_eq!(parsed[1].mode, 5);
    assert_eq!(parsed[1].color_rgb, 0xFF0000);
    assert_eq!(parsed[1].text, "Top <hi> & \"ok\" A 中");

    let inputs = to_zig_danmaku_inputs(&parsed, 1.0);
    let mut engine = DanmakuEngine::new().expect("create Zig DanmakuEngine");
    engine
        .configure(DanmakuViewport {
            width: 800.0,
            height: 400.0,
            line_height: 36.0,
            top_margin: 10.0,
            area_ratio: 1.0,
            density_limit: 0,
            speed_scale: 1.0,
        })
        .unwrap();
    engine.load(&inputs).unwrap();
    let placements = engine.step(1600).unwrap();
    assert_eq!(placements.len(), 2);

    // Wiremock HTTP test for compressed list.so, web/view metadata, and .webmask fetch + Zig MaskDecoder.
    let server = MockServer::start().await;
    let svg = br#"<svg viewBox="0 0 100 100"><path fill-rule="evenodd" d="M0,0 H100 V100 H0 Z M30,30 H70 V70 H30 Z"/></svg>"#;
    let webmask = build_webmask(svg, 100);
    let mask_url = format!("{}/mask.webmask", server.uri());

    Mock::given(method("GET"))
        .and(path("/x/v1/dm/list.so"))
        .and(query_param("oid", "555"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(raw_deflate_stored(xml.as_bytes()), "application/octet-stream"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/v2/dm/web/view"))
        .and(query_param("oid", "555"))
        .and(query_param("pid", "444"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "count": 2, "dm_mask": { "web_mask": mask_url } }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mask.webmask"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(webmask, "application/octet-stream"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/huge.webmask"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-length", (MAX_MASK_BYTES + 1).to_string().as_str())
                .set_body_raw(vec![0u8; 4], "application/octet-stream"),
        )
        .mount(&server)
        .await;

    let store = Arc::new(MemorySessionStore::new());
    let sessions = SessionManager::new(store);
    let config = BiliHttpClientConfig::with_bases(
        server.uri(),
        server.uri(),
        server.uri(),
        server.uri(),
    );
    let http = BiliHttpClient::new_with_config(sessions, config).unwrap();
    let dm = DanmakuClient::new(http);

    let fetched = dm.fetch_danmaku_list(555).await.unwrap();
    assert_eq!(fetched.len(), 2);

    let mask_asset = dm
        .fetch_mask_for_video(444, 555)
        .await
        .unwrap()
        .expect("mask asset");
    assert_eq!(mask_asset.format, MaskFormat::WebMask);

    let mut decoder = MaskDecoder::new().unwrap();
    decoder.load(mask_asset.format, &mask_asset.bytes).unwrap();
    let mut alpha = [0u8; 100];
    assert!(decoder.rasterize_at(100, 10, 10, &mut alpha).unwrap());
    assert_eq!(alpha[0], 0x00);
    assert_eq!(alpha[5 * 10 + 5], 0xFF);

    let huge_url = format!("{}/huge.webmask", server.uri());
    assert!(matches!(
        dm.download_mask_bytes(&huge_url, MaskFormat::WebMask).await,
        Err(BiliError::Danmaku(_))
    ));
}

#[tokio::test]
async fn playback_session_orchestrator_end_to_end_pipeline() {
    let server = MockServer::start().await;
    let now = now_secs();
    let video_url = format!("{}/v.m4s", server.uri());
    let audio_url = format!("{}/a.m4s", server.uri());
    let mask_url = format!("{}/pipe.webmask", server.uri());
    let xml = r#"<i><d p="0.800,1,24,16777215,1,0,u1,1,7">Orchestrated</d><d p="1.000,5,24,65535,1,0,u2,2,8">Top</d></i>"#;
    let svg = br#"<svg viewBox="0 0 100 100"><path fill-rule="evenodd" d="M0,0 H100 V100 H0 Z M30,30 H70 V70 H30 Z"/></svg>"#;

    Mock::given(method("POST"))
        .and(path("/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "created_at": now,
                "ttl": 259200,
                "nav": {
                    "img": "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png",
                    "sub": "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png"
                }
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/player/wbi/playurl"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "quality": 80,
                "dash": {
                    "video": [
                        {
                            "id": 80,
                            "baseUrl": video_url,
                            "bandwidth": 900000,
                            "mimeType": "video/mp4",
                            "codecs": "avc1.640028",
                            "width": 1920,
                            "height": 1080,
                            "SegmentBase": { "Initialization": "0-799", "indexRange": "800-999" }
                        },
                        {
                            "id": 80,
                            "baseUrl": video_url,
                            "bandwidth": 750000,
                            "mimeType": "video/mp4",
                            "codecs": "av01.0.08M.08",
                            "width": 1920,
                            "height": 1080,
                            "SegmentBase": { "Initialization": "0-799", "indexRange": "800-999" }
                        }
                    ],
                    "audio": [{
                        "id": 30280,
                        "baseUrl": audio_url,
                        "bandwidth": 192000,
                        "mimeType": "audio/mp4",
                        "codecs": "mp4a.40.2",
                        "SegmentBase": { "Initialization": "0-599", "indexRange": "600-799" }
                    }]
                }
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v.m4s"))
        .and(header("range", "bytes=0-15"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-range", "bytes 0-15/1024")
                .set_body_raw(b"0123456789ABCDEF".to_vec(), "video/mp4"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/v1/dm/list.so"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(xml.as_bytes().to_vec(), "text/xml"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/v2/dm/web/view"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "count": 2, "dm_mask": { "web_mask": mask_url } }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/pipe.webmask"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(build_webmask(svg, 100), "application/octet-stream"),
        )
        .mount(&server)
        .await;

    let store = Arc::new(MemorySessionStore::new());
    let sessions = SessionManager::new(store);
    let config = BiliHttpClientConfig::with_bases(
        server.uri(),
        server.uri(),
        server.uri(),
        server.uri(),
    );
    let http = BiliHttpClient::new_with_config(sessions, config).unwrap();
    let player = PlayerClient::new(http.clone());
    let danmaku = DanmakuClient::new(http);
    let raw_client = build_guest_reqwest_client().unwrap();
    let proxy = Arc::new(LoopbackProxy::start_with_ring_capacity(raw_client.clone(), 4096).await.unwrap());
    let backend = Arc::new(PreviewClockBackend::new(NativeDecodeConfig::default()));

    let orchestrator = PlaybackSessionOrchestrator::new(player, danmaku, proxy.clone(), backend.clone());
    let opts = PlaybackSessionOptions {
        preferred_qn: 80,
        force_bilibili_referer: true,
        duration_secs: 30.0,
        ..PlaybackSessionOptions::default()
    };
    let handle = orchestrator
        .open_video("BV1PIPE00001", 9001, 8001, "Pipeline", "Lan", opts)
        .await
        .expect("open video session");

    assert_eq!(handle.danmaku_count(), 2);
    assert!(handle.mask_loaded());
    let manifest = handle.hls_master_manifest().expect("HLS master manifest");
    assert!(manifest.contains("#EXT-X-VERSION:7"));
    assert!(manifest.contains("av01.0.08M.08"));

    let proxy_video = handle.proxy_video_url().expect("proxy video url");
    let resp = raw_client
        .get(proxy_video)
        .header(RANGE, "bytes=0-15")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 206);
    assert_eq!(resp.bytes().await.unwrap().as_ref(), b"0123456789ABCDEF");

    handle.play().await.unwrap();
    handle.set_speed(1.5).await.unwrap();
    handle.set_volume(0.6).await.unwrap();
    handle.set_audio_only(true);
    handle.seek_ms(1000).await.unwrap();
    assert_eq!(handle.clock().position_ms(), 1000);
    backend.advance_ms(200);
    assert_eq!(handle.clock().position_ms(), 1300);

    let placements = handle.step_danmaku(1000).unwrap();
    assert_eq!(placements.len(), 2);
    let mask_alpha = handle.step_mask(100, 10, 10).unwrap().expect("active mask");
    assert_eq!(mask_alpha[0], 0x00);
    assert_eq!(mask_alpha[5 * 10 + 5], 0xFF);

    let diag = handle.diagnostics_summary().await;
    assert_eq!(diag.video_codec, "av01.0.08M.08");
    assert_eq!(diag.video_ring_buffered_bytes, 16);
    assert!(diag.audio_only);
    assert!((diag.speed - 1.5).abs() < 1e-5);
    assert!((diag.volume - 0.6).abs() < 1e-5);

    handle.stop().await.unwrap();
    assert_eq!(backend.state(), PlaybackState::Idle);
    assert!(handle.diagnostics_summary().await.video_ring_buffered_bytes == 0);
}

#[test]
fn native_bridge_backends_zero_copy_and_audio_only_contracts() {
    let streams = [
        DashStream {
            id: 80,
            base_url: "https://example.com/h264.m4s".to_string(),
            backup_urls: Vec::new(),
            bandwidth: 2_000_000,
            mime_type: "video/mp4".to_string(),
            codecs: "avc1.640028".to_string(),
            width: 1920,
            height: 1080,
            init_range: None,
            index_range: None,
        },
        DashStream {
            id: 80,
            base_url: "https://example.com/hevc.m4s".to_string(),
            backup_urls: Vec::new(),
            bandwidth: 1_500_000,
            mime_type: "video/mp4".to_string(),
            codecs: "hev1.1.6.L120.90".to_string(),
            width: 1920,
            height: 1080,
            init_range: None,
            index_range: None,
        },
        DashStream {
            id: 80,
            base_url: "https://example.com/av1.m4s".to_string(),
            backup_urls: Vec::new(),
            bandwidth: 1_200_000,
            mime_type: "video/mp4".to_string(),
            codecs: "av01.0.08M.08".to_string(),
            width: 1920,
            height: 1080,
            init_range: None,
            index_range: None,
        },
    ];
    let picked = select_best_video_stream(
        &streams,
        80,
        &[
            VideoCodecPreference::Av1,
            VideoCodecPreference::Hevc,
            VideoCodecPreference::H264,
        ],
    )
    .expect("picked");
    assert_eq!(picked.codecs, "av01.0.08M.08");

    let android = AndroidNdkBridgeBackend::new(NativeDecodeConfig::default());
    android.attach_oes_surface(ZeroCopySurfaceHandle::AndroidOesHardwareBuffer {
        hardware_buffer_ptr: 0x1000,
        native_window_ptr: 0x2000,
        oes_texture_id: 7,
        width: 1920,
        height: 1080,
        transform_matrix: [0.0; 16],
    });
    assert!(android.diagnostics().zero_copy_active);
    android.set_audio_only(true);
    assert!(!android.diagnostics().zero_copy_active);
    assert!(android.surface_handle().is_none());

    let ios = IosAvPlayerBridgeBackend::new(NativeDecodeConfig::default());
    ios.attach_metal_texture(ZeroCopySurfaceHandle::MetalTextureHandle {
        texture_ptr: 0x3000,
        width: 1920,
        height: 1080,
        pixel_format: 80,
        plane_index: 0,
    });
    assert!(ios.diagnostics().zero_copy_active);
    ios.set_audio_only(true);
    assert!(!ios.diagnostics().zero_copy_active);
    assert!(ios.surface_handle().is_none());

    let _platform = create_platform_backend(NativeDecodeConfig::default());
}
