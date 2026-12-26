use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bili_core::api::{strip_highlight_tags, CommentSortMode, PlayerClient, SearchClient};
use bili_core::http::{
    build_guest_reqwest_client, BiliHttpClient, BiliHttpClientConfig, DART_PLAYURL_UA,
};
use bili_core::media::{
    generate_ios_fmp4_hls_master, generate_ios_fmp4_hls_media, HlsAudioRendition, HlsVariant,
    LoopbackProxy, NativeBridgeCapabilities, PlatformOs, PlaybackClock,
};
use bili_core::session::{
    storage_key_for_sessdata, AccountCookieSession, CookieMap, MemorySessionStore, SessionManager,
};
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

async fn mount_wbi_ticket(server: &MockServer) {
    let now = now_secs();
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
        .mount(server)
        .await;
}

#[tokio::test]
async fn search_trending_suggest_and_video_em_stripping() {
    assert_eq!(
        strip_highlight_tags("<em class=\"keyword\">Rust</em> &amp; 岚 &lt;2026&gt; &#39;hi&#39;"),
        "Rust & 岚 <2026> 'hi'"
    );

    let server = MockServer::start().await;
    mount_wbi_ticket(&server).await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/wbi/search/square"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "trending": {
                    "list": [
                        { "keyword": "lan", "show_name": "岚 客户端", "icon": "https://i0.hdslb.com/hot.png" },
                        { "keyword": "rust", "show_name": "Rust 异步", "word_type": 0 }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/main/suggest"))
        .and(query_param("term", "ru"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "result": {
                "tag": [
                    { "value": "rust 教程" },
                    { "value": "rust makepad" }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/wbi/search/type"))
        .and(query_param("search_type", "video"))
        .and(query_param("keyword", "岚"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "result": [
                    {
                        "bvid": "BV1SRC000001",
                        "aid": 42,
                        "cid": 100,
                        "title": "<em class=\"keyword\">岚</em> 视频 &amp; 评测",
                        "author": "岚作者",
                        "mid": 88,
                        "pic": "//i0.hdslb.com/bfs/archive/search.jpg",
                        "duration": "12:34",
                        "play": 54321,
                        "video_review": 321,
                        "pubdate": 1700000000,
                        "typename": "科技"
                    }
                ]
            }
        })))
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
    let search = SearchClient::new(http);

    let trending = search.fetch_trending().await.expect("trending");
    assert_eq!(trending.len(), 2);
    assert!(trending[0].is_hot);
    assert!(!trending[1].is_hot);
    assert_eq!(trending[0].show_name, "岚 客户端");

    assert!(search.fetch_suggest("   ").await.unwrap().is_empty());
    let suggests = search.fetch_suggest("ru").await.expect("suggest");
    assert_eq!(suggests, vec!["rust 教程", "rust makepad"]);

    let videos = search.search_videos("岚", 1).await.expect("search videos");
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].title, "岚 视频 & 评测");
    assert_eq!(videos[0].duration_secs, 754);
    assert_eq!(
        videos[0].cover_url,
        "https://i0.hdslb.com/bfs/archive/search.jpg@480w_300h_1c.jpg"
    );
    assert_eq!(videos[0].view_count, 54321);
    assert_eq!(videos[0].danmaku_count, 321);
}

#[tokio::test]
async fn player_detail_comments_nested_replies_and_playurl_guest_fallback() {
    let server = MockServer::start().await;
    mount_wbi_ticket(&server).await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/view/detail"))
        .and(query_param("bvid", "BV1DET000001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "View": {
                    "bvid": "BV1DET000001",
                    "aid": 9001,
                    "cid": 8001,
                    "title": "详情测试",
                    "desc": "简介内容",
                    "pic": "http://i0.hdslb.com/bfs/archive/det.jpg",
                    "duration": 240,
                    "pubdate": 1700000100,
                    "owner": { "name": "UP主", "mid": 77, "face": "//i0.hdslb.com/face.jpg" },
                    "stat": { "view": 1000, "danmaku": 50, "like": 200, "coin": 30, "favorite": 40, "share": 10 },
                    "pages": [
                        { "cid": 8001, "page": 1, "part": "P1", "duration": 120 },
                        { "cid": 8002, "page": 2, "part": "P2", "duration": 120 }
                    ]
                },
                "Related": [
                    {
                        "bvid": "BV1REL000002",
                        "aid": 9002,
                        "cid": 8003,
                        "title": "相关视频",
                        "pic": "https://i0.hdslb.com/bfs/archive/rel.jpg",
                        "duration": 60,
                        "owner": { "name": "相关UP", "mid": 66 },
                        "stat": { "view": 500, "danmaku": 5 }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/v2/reply"))
        .and(query_param("oid", "9001"))
        .and(query_param("sort", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "replies": [
                    {
                        "rpid": 111,
                        "mid": 55,
                        "member": { "uname": "评论者" },
                        "content": { "message": "好视频" },
                        "like": 12,
                        "ctime": 1700000200,
                        "rcount": 1,
                        "replies": [
                            {
                                "rpid": 112,
                                "mid": 56,
                                "member": { "uname": "楼中楼" },
                                "content": { "message": "赞同" },
                                "like": 3,
                                "ctime": 1700000201,
                                "rcount": 0
                            }
                        ]
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/v2/reply/reply"))
        .and(query_param("oid", "9001"))
        .and(query_param("root", "111"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "replies": [
                    {
                        "rpid": 112,
                        "mid": 56,
                        "member": { "uname": "楼中楼" },
                        "content": { "message": "赞同" },
                        "like": 3,
                        "ctime": 1700000201
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    // First authenticated call returns -351; second ephemeral guest retry succeeds.
    Mock::given(method("GET"))
        .and(path("/x/player/wbi/playurl"))
        .and(query_param("fnval", "4048"))
        .and(query_param("fourk", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -351,
            "message": "risk control"
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/player/wbi/playurl"))
        .and(query_param("fnval", "4048"))
        .and(query_param("fourk", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "quality": 80,
                "dash": {
                    "video": [{
                        "id": 80,
                        "baseUrl": "https://upos.bilivideo.com/v.m4s",
                        "backupUrl": ["https://bak.bilivideo.com/v.m4s"],
                        "bandwidth": 1200000,
                        "mimeType": "video/mp4",
                        "codecs": "avc1.640028",
                        "width": 1920,
                        "height": 1080,
                        "SegmentBase": { "Initialization": "0-899", "indexRange": "900-1199" }
                    }],
                    "audio": [{
                        "id": 30280,
                        "baseUrl": "https://upos.bilivideo.com/a.m4s",
                        "bandwidth": 192000,
                        "mimeType": "audio/mp4",
                        "codecs": "mp4a.40.2",
                        "SegmentBase": { "Initialization": "0-799", "indexRange": "800-1099" }
                    }]
                },
                "durl": [{ "url": "https://upos.bilivideo.com/fallback.flv" }]
            }
        })))
        .mount(&server)
        .await;

    let store = Arc::new(MemorySessionStore::new());
    let sessions = SessionManager::new(store);
    let sess = AccountCookieSession {
        storage_key: storage_key_for_sessdata("acct_play"),
        mid: 4242,
        uname: "Tester".to_string(),
        face: String::new(),
        sess_data: "acct_play".to_string(),
        bili_jct: "jct_play".to_string(),
        dede_user_id: "4242".to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1,
    };
    let mut jar = CookieMap::new();
    jar.insert("SESSDATA".to_string(), "acct_play".to_string());
    jar.insert("bili_jct".to_string(), "jct_play".to_string());
    sessions.upsert_and_activate(sess, jar).await.unwrap();

    let config = BiliHttpClientConfig::with_bases(
        server.uri(),
        server.uri(),
        server.uri(),
        server.uri(),
    );
    let http = BiliHttpClient::new_with_config(sessions, config).unwrap();
    let player = PlayerClient::new(http);

    let detail = player.fetch_video_detail("BV1DET000001").await.unwrap();
    assert_eq!(detail.aid, 9001);
    assert_eq!(detail.pages.len(), 2);
    assert_eq!(detail.related.len(), 1);
    assert_eq!(detail.like_count, 200);

    let comments = player.fetch_comments(9001, CommentSortMode::Hot, 1).await.unwrap();
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].sub_replies.len(), 1);

    let nested = player.fetch_nested_replies(9001, 111, 1).await.unwrap();
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].rpid, 112);

    let playurl = player.fetch_playurl("BV1DET000001", 8001, 80).await.unwrap();
    assert_eq!(playurl.quality, 80);
    assert_eq!(playurl.dash_video.len(), 1);
    assert_eq!(playurl.dash_video[0].init_range, Some((0, 899)));
    assert_eq!(playurl.dash_video[0].index_range, Some((900, 1199)));
    assert_eq!(playurl.dash_audio.len(), 1);
    assert_eq!(playurl.durl_urls, vec!["https://upos.bilivideo.com/fallback.flv"]);

    let reqs = server.received_requests().await.unwrap();
    let play_reqs: Vec<_> = reqs
        .iter()
        .filter(|r| r.url.path() == "/x/player/wbi/playurl")
        .collect();
    assert_eq!(play_reqs.len(), 2);
    assert_eq!(
        play_reqs[0]
            .headers
            .get("user-agent")
            .and_then(|v| v.to_str().ok()),
        Some(DART_PLAYURL_UA)
    );
    assert_eq!(
        play_reqs[0]
            .headers
            .get("x-bili-mid")
            .and_then(|v| v.to_str().ok()),
        Some("4242")
    );
    // Second retry must use ephemeral guest cookies with zero account credentials.
    let retry_cookie = play_reqs[1]
        .headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(retry_cookie.starts_with("buvid3="));
    assert!(!retry_cookie.contains("acct_play"));
    assert!(play_reqs[1].headers.get("x-bili-mid").is_none());
}

#[tokio::test]
async fn loopback_proxy_enforces_token_streams_ranges_via_ring_buffer() {
    let upstream = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/media.m4s"))
        .and(header("range", "bytes=0-9"))
        .and(header("referer", "https://www.bilibili.com/"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-range", "bytes 0-9/20")
                .set_body_raw(b"0123456789".to_vec(), "video/mp4"),
        )
        .expect(1)
        .mount(&upstream)
        .await;
    Mock::given(method("GET"))
        .and(path("/media.m4s"))
        .and(header("range", "bytes=10-19"))
        .and(header("referer", "https://www.bilibili.com/"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-range", "bytes 10-19/20")
                .set_body_raw(b"abcdefghij".to_vec(), "video/mp4"),
        )
        .expect(1)
        .mount(&upstream)
        .await;

    let client = build_guest_reqwest_client().unwrap();
    let proxy = LoopbackProxy::start_with_ring_capacity(client.clone(), 64)
        .await
        .expect("start loopback proxy");
    assert_eq!(proxy.token().len(), 32);

    let stream_url = proxy
        .register_stream_with_referer(
            "vid0",
            "media.m4s",
            format!("{}/media.m4s", upstream.uri()),
            Vec::new(),
            "video/mp4".to_string(),
            true,
        )
        .await
        .expect("register stream");

    // Missing or wrong token must be rejected with 403 before touching upstream.
    let no_token = client
        .get(format!("http://127.0.0.1:{}/media.m4s", proxy.local_addr().port()))
        .send()
        .await
        .unwrap();
    assert_eq!(no_token.status().as_u16(), 403);

    let wrong_token = client
        .get(format!(
            "http://127.0.0.1:{}/s/00000000000000000000000000000000/vid0/media.m4s",
            proxy.local_addr().port()
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(wrong_token.status().as_u16(), 403);

    let missing_stream = client
        .get(format!(
            "http://127.0.0.1:{}/s/{}/unknown/media.m4s",
            proxy.local_addr().port(),
            proxy.token()
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_stream.status().as_u16(), 404);

    // First range request misses MediaRingBuffer and fetches from upstream.
    let resp1 = client
        .get(&stream_url)
        .header(RANGE, "bytes=0-9")
        .send()
        .await
        .unwrap();
    assert_eq!(resp1.status().as_u16(), 206);
    assert_eq!(
        resp1.headers().get("content-range").and_then(|v| v.to_str().ok()),
        Some("bytes 0-9/20")
    );
    assert_eq!(
        resp1.headers().get("x-lan-cache").and_then(|v| v.to_str().ok()),
        Some("miss")
    );
    assert_eq!(resp1.bytes().await.unwrap().as_ref(), b"0123456789");

    let stats1 = proxy.stream_ring_stats("vid0").await.expect("ring stats");
    assert_eq!(stats1.start_offset, 0);
    assert_eq!(stats1.end_offset, 10);
    assert_eq!(stats1.buffered_bytes, 10);

    // Second identical range request is served directly from Zig MediaRingBuffer.
    let resp2 = client
        .get(&stream_url)
        .header(RANGE, "bytes=0-9")
        .send()
        .await
        .unwrap();
    assert_eq!(resp2.status().as_u16(), 206);
    assert_eq!(
        resp2.headers().get("x-lan-cache").and_then(|v| v.to_str().ok()),
        Some("hit")
    );
    assert_eq!(resp2.bytes().await.unwrap().as_ref(), b"0123456789");

    // Next contiguous range streams from upstream and appends into ring buffer.
    let resp3 = client
        .get(&stream_url)
        .header(RANGE, "bytes=10-19")
        .send()
        .await
        .unwrap();
    assert_eq!(resp3.status().as_u16(), 206);
    assert_eq!(resp3.bytes().await.unwrap().as_ref(), b"abcdefghij");
    let stats2 = proxy.stream_ring_stats("vid0").await.expect("ring stats");
    assert_eq!(stats2.end_offset, 20);
    assert_eq!(stats2.buffered_bytes, 20);

    // Invalid range is rejected with 416.
    let bad_range = client
        .get(&stream_url)
        .header(RANGE, "bytes=10-5")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_range.status().as_u16(), 416);

    let upstream_reqs = upstream.received_requests().await.unwrap();
    assert_eq!(upstream_reqs.len(), 2);
    for req in &upstream_reqs {
        assert!(req.headers.get("cookie").is_none());
    }

    proxy.shutdown().await;
}

#[test]
fn ios_fmp4_hls_manifests_and_playback_backend_contract() {
    let master = generate_ios_fmp4_hls_master(
        &[HlsVariant {
            bandwidth: 1_200_000,
            width: 1920,
            height: 1080,
            codecs: "avc1.640028,mp4a.40.2",
            playlist_url: "video.m3u8",
            audio_group: Some("audio"),
        }],
        &[HlsAudioRendition {
            group_id: "audio",
            name: "Default",
            language: "zh",
            playlist_url: "audio.m3u8",
            is_default: true,
        }],
    );
    assert!(master.contains("#EXT-X-VERSION:7"));
    assert!(master.contains("#EXT-X-MEDIA:TYPE=AUDIO"));
    assert!(master.contains("GROUP-ID=\"audio\""));
    assert!(master.contains("#EXT-X-STREAM-INF:BANDWIDTH=1200000,RESOLUTION=1920x1080"));
    assert!(master.contains("video.m3u8"));

    let media = generate_ios_fmp4_hls_media(
        "http://127.0.0.1:12345/s/tok/v/media.m4s",
        (0, 899),
        (900, 1199),
        Some(5000),
        12.5,
    );
    assert!(media.contains("#EXT-X-VERSION:7"));
    assert!(media.contains("#EXT-X-TARGETDURATION:13"));
    assert!(media.contains("#EXT-X-MAP:URI=\"http://127.0.0.1:12345/s/tok/v/media.m4s\",BYTERANGE=\"900@0\""));
    assert!(media.contains("#EXTINF:12.500,"));
    assert!(media.contains("#EXT-X-BYTERANGE:3800@1200"));
    assert!(media.contains("#EXT-X-ENDLIST"));

    let clock = PlaybackClock::new();
    assert_eq!(clock.position_ms(), 0);
    assert!(!clock.is_playing());
    clock.set_duration_ms(120_000);
    clock.set_position_ms(45_678);
    clock.set_playing(true);
    assert_eq!(clock.duration_ms(), 120_000);
    assert_eq!(clock.position_ms(), 45_678);
    assert!(clock.is_playing());

    let ios = NativeBridgeCapabilities::ios_contract();
    assert_eq!(ios.platform, PlatformOs::Ios);
    assert!(ios.zero_copy_video_path.contains("CVMetalTextureCache"));
    assert_eq!(ios.audio_path, "AVAudioSession");
    assert_eq!(ios.system_media_controls, "MPNowPlayingInfoCenter");

    let android = NativeBridgeCapabilities::android_contract();
    assert_eq!(android.platform, PlatformOs::Android);
    assert!(android.zero_copy_video_path.contains("OesDecodeSurface"));
    assert_eq!(android.audio_path, "AAudio");
    assert_eq!(android.system_media_controls, "MediaSession");
}
