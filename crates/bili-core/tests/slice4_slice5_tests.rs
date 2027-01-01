use std::fs;
use std::path::{Path, PathBuf};

use bili_core::api::{
    build_auth_packet, build_heartbeat_packet, decode_live_ws_frame, BangumiFollowStatus,
    CommentPostRequest, DanmakuPostRequest, DiscoverChannel, DraftContext, DynamicClient,
    DynamicFeedFilter, DynamicMedia, GuestDraftPool, LibraryClient, LiveClient, LiveRoomEvent,
    MessageClient, MessageFeedKind, RelationAction, ReportRequest, ReportTarget, SocialClient,
    LIVE_HEADER_LEN, LIVE_OP_AUTH, LIVE_OP_AUTH_REPLY, LIVE_OP_COMMAND, LIVE_OP_HEARTBEAT,
    LIVE_OP_HEARTBEAT_REPLY,
};
use bili_core::media::{
    AudioInterruptionReason, AudioQueueController, AudioTrack, OfflineCacheManager,
    OfflineTaskState, SleepTimer, SoftSuspendState, SOFT_SUSPEND_WINDOW_MS,
};
use bili_core::session::{storage_key_for_sessdata, AccountSession};
use bili_core::{
    BiliError, CodecPriority, LanSettings, NativeBridgeMode, SettingsCategory, SettingsStore,
};
use lan_zig_ffi::LivePacketCodec;
use serde_json::{json, Value};
use uuid::Uuid;
use wiremock::matchers::{body_string_contains, header_exists, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("lan-s45-{label}-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn make_auth_session(mid: u64) -> AccountSession {
    let sess = format!("sess_token_{mid}");
    AccountSession {
        storage_key: storage_key_for_sessdata(&sess),
        mid,
        uname: format!("user_{mid}"),
        face: "https://i0.hdslb.com/bfs/face/demo.jpg".to_string(),
        sess_data: sess,
        bili_jct: format!("csrf_jct_{mid}"),
        dede_user_id: mid.to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1_700_000_000_000,
    }
}

fn make_guest_session() -> AccountSession {
    AccountSession {
        storage_key: String::new(),
        mid: 0,
        uname: String::new(),
        face: String::new(),
        sess_data: String::new(),
        bili_jct: String::new(),
        dede_user_id: String::new(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 0,
    }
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

fn zlib_stored(payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    if payload.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    } else {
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
    out.extend_from_slice(&adler32(payload).to_be_bytes());
    out
}

fn brotli_uncompressed(payload: &[u8]) -> Vec<u8> {
    assert!(!payload.is_empty() && payload.len() <= 65536);
    let mlen_m1 = (payload.len() - 1) as u16;
    let mut out = Vec::with_capacity(4 + payload.len());
    out.push(((mlen_m1 & 0x0F) << 4) as u8);
    out.push(((mlen_m1 >> 4) & 0xFF) as u8);
    out.push((((mlen_m1 >> 12) & 0x0F) | 0x10) as u8);
    out.extend_from_slice(payload);
    out.push(0x03);
    out
}

fn sample_track(idx: u64) -> AudioTrack {
    AudioTrack {
        bvid: format!("BV1test{idx:05}"),
        cid: 1000 + idx,
        title: format!("Track {idx}"),
        artist: format!("Artist {idx}"),
        cover_url: format!("https://i0.hdslb.com/bfs/archive/t{idx}.jpg"),
        duration_secs: 180 + idx * 10,
        is_live: false,
        room_id: None,
    }
}

// ---------- 1. Slice 4: Dynamic Portal & Feed ----------

#[tokio::test]
async fn dynamic_portal_and_feed_filters_work_offline() {
    let server = MockServer::start().await;
    let session = make_auth_session(42);
    let client = DynamicClient::with_base_url(server.uri()).expect("dynamic client");

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-dynamic/v1/portal"))
        .and(header_exists("cookie"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "up_list": [
                    {
                        "mid": 1001,
                        "uname": "UP Alpha",
                        "face": "http://i0.hdslb.com/bfs/face/alpha.jpg",
                        "has_update": true
                    },
                    {
                        "mid": 1002,
                        "uname": "UP Beta",
                        "face": "https://i0.hdslb.com/bfs/face/beta.jpg",
                        "has_update": false
                    }
                ],
                "live_users": {
                    "items": [
                        {
                            "mid": 1001,
                            "uname": "UP Alpha",
                            "face": "https://i0.hdslb.com/bfs/face/alpha.jpg",
                            "room_id": 778899
                        },
                        {
                            "mid": 1003,
                            "uname": "UP Gamma Live",
                            "face": "https://i0.hdslb.com/bfs/face/gamma.jpg",
                            "room_id": 998877
                        }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    let portal = client
        .fetch_portal(Some(&session))
        .await
        .expect("fetch portal");
    assert_eq!(portal.len(), 3);
    assert_eq!(portal[0].mid, 1001);
    assert!(portal[0].has_update);
    assert!(portal[0].is_live);
    assert_eq!(portal[0].room_id, Some(778899));
    assert_eq!(portal[1].mid, 1002);
    assert!(!portal[1].is_live);
    assert_eq!(portal[1].room_id, None);
    assert_eq!(portal[2].mid, 1003);
    assert!(portal[2].is_live);
    assert_eq!(portal[2].room_id, Some(998877));

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-dynamic/v1/feed/all"))
        .and(query_param("type", "all"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "has_more": true,
                "offset": "99001122",
                "update_baseline": "99001199",
                "update_num": 2,
                "items": [
                    {
                        "id_str": "dyn_video_1",
                        "type": "DYNAMIC_TYPE_AV",
                        "modules": {
                            "module_author": {
                                "mid": 1001,
                                "name": "UP Alpha",
                                "face": "https://i0.hdslb.com/bfs/face/alpha.jpg",
                                "pub_time": "10分钟前",
                                "pub_ts": 1700001000,
                                "pub_action": "投稿了视频"
                            },
                            "module_dynamic": {
                                "desc": { "text": "新视频上线" },
                                "major": {
                                    "type": "MAJOR_TYPE_ARCHIVE",
                                    "archive": {
                                        "bvid": "BV1xx411c7mD",
                                        "aid": "170001",
                                        "title": "Rust + Zig 架构实战",
                                        "cover": "http://i0.hdslb.com/bfs/archive/v1.jpg",
                                        "duration_text": "12:34",
                                        "stat": { "play": "1.2万", "danmaku": "234" }
                                    }
                                }
                            },
                            "module_stat": {
                                "like": { "count": 512 },
                                "comment": { "count": 48 },
                                "forward": { "count": 19 }
                            }
                        }
                    },
                    {
                        "id_str": "dyn_draw_2",
                        "type": "DYNAMIC_TYPE_DRAW",
                        "modules": {
                            "module_author": {
                                "mid": 1002,
                                "name": "UP Beta",
                                "face": "https://i0.hdslb.com/bfs/face/beta.jpg",
                                "pub_time": "1小时前",
                                "pub_ts": 1700000000,
                                "pub_action": ""
                            },
                            "module_dynamic": {
                                "desc": { "text": "实拍图集" },
                                "major": {
                                    "type": "MAJOR_TYPE_DRAW",
                                    "draw": {
                                        "items": [
                                            { "src": "https://i0.hdslb.com/bfs/new_dyn/1.jpg", "width": 1920, "height": 1080 }
                                        ]
                                    }
                                }
                            },
                            "module_stat": {
                                "like": { "count": 88 },
                                "comment": { "count": 6 },
                                "forward": { "count": 2 }
                            }
                        }
                    },
                    {
                        "id_str": "dyn_live_3",
                        "type": "DYNAMIC_TYPE_LIVE_RCMD",
                        "modules": {
                            "module_author": {
                                "mid": 1003,
                                "name": "UP Gamma",
                                "face": "https://i0.hdslb.com/bfs/face/gamma.jpg",
                                "pub_time": "刚刚",
                                "pub_ts": 1700002000,
                                "pub_action": "直播了"
                            },
                            "module_dynamic": {
                                "major": {
                                    "type": "MAJOR_TYPE_LIVE_RCMD",
                                    "live_rcmd": {
                                        "content": "{\"live_play_info\":{\"room_id\":998877,\"title\":\"深夜写代码\",\"cover\":\"https://i0.hdslb.com/bfs/live/c.jpg\",\"live_status\":1}}"
                                    }
                                }
                            },
                            "module_stat": {
                                "like": { "count": 5 },
                                "comment": { "count": 1 },
                                "forward": { "count": 0 }
                            }
                        }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-dynamic/v1/feed/all"))
        .and(query_param("type", "video"))
        .and(query_param("offset", "99001122"))
        .and(query_param("host_mid", "1001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "has_more": false, "offset": "", "items": [] }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-dynamic/v1/feed/all"))
        .and(query_param("type", "article"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "has_more": false, "offset": "", "items": [] }
        })))
        .mount(&server)
        .await;

    let all_page = client
        .fetch_feed(Some(&session), DynamicFeedFilter::All, None, None)
        .await
        .expect("fetch all feed");
    assert!(all_page.has_more);
    assert_eq!(all_page.offset.as_deref(), Some("99001122"));
    assert_eq!(all_page.update_num, 2);
    assert_eq!(all_page.items.len(), 3);

    match &all_page.items[0].media {
        DynamicMedia::VideoArchive {
            bvid,
            aid,
            title,
            duration_text,
            ..
        } => {
            assert_eq!(bvid, "BV1xx411c7mD");
            assert_eq!(*aid, 170001);
            assert_eq!(title, "Rust + Zig 架构实战");
            assert_eq!(duration_text, "12:34");
        }
        other => panic!("expected VideoArchive, got {other:?}"),
    }
    assert_eq!(all_page.items[0].stat.like, 512);

    match &all_page.items[1].media {
        DynamicMedia::Images(imgs) => {
            assert_eq!(imgs.len(), 1);
            assert_eq!(imgs[0].width, 1920);
        }
        other => panic!("expected Images, got {other:?}"),
    }

    match &all_page.items[2].media {
        DynamicMedia::LiveRoom {
            room_id,
            title,
            live_status,
            ..
        } => {
            assert_eq!(*room_id, 998877);
            assert_eq!(title, "深夜写代码");
            assert_eq!(*live_status, 1);
        }
        other => panic!("expected LiveRoom, got {other:?}"),
    }

    let video_page = client
        .fetch_feed(
            Some(&session),
            DynamicFeedFilter::Video,
            Some("99001122"),
            Some(1001),
        )
        .await
        .expect("fetch video filter");
    assert!(!video_page.has_more);

    let article_page = client
        .fetch_feed(None, DynamicFeedFilter::Article, None, None)
        .await
        .expect("fetch article filter");
    assert!(article_page.items.is_empty());
}

// ---------- 2. Slice 4: Social Writes & 12A Guest Draft Pool ----------

#[tokio::test]
async fn social_write_actions_auth_guards_and_guest_draft_pool() {
    let server = MockServer::start().await;
    let client = SocialClient::with_base_url(server.uri()).expect("social client");
    let guest = make_guest_session();
    let mut missing_csrf = make_auth_session(77);
    missing_csrf.bili_jct.clear();

    // AuthRequired guards reject guest / missing bili_jct without hitting network.
    assert!(matches!(
        client.set_like(&guest, 100, true).await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client.triple_action(&missing_csrf, 100).await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client.add_coin(&guest, 100, 1, true).await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client.list_fav_folders(&guest, 77, None).await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client.update_fav_folders(&missing_csrf, 100, &[1], &[]).await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client
            .post_comment(&guest, &CommentPostRequest::video_root(100, "hello"))
            .await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client
            .post_danmaku(&guest, &DanmakuPostRequest::scroll(100, 200, 1500, "dm"))
            .await,
        Err(BiliError::AuthRequired)
    ));
    assert!(matches!(
        client
            .modify_relation(&missing_csrf, 999, RelationAction::Follow)
            .await,
        Err(BiliError::AuthRequired)
    ));

    let session = make_auth_session(77);

    // Input validation checks.
    assert!(matches!(
        client.add_coin(&session, 100, 0, false).await,
        Err(BiliError::InvalidInput(_))
    ));
    assert!(matches!(
        client.add_coin(&session, 100, 3, false).await,
        Err(BiliError::InvalidInput(_))
    ));
    assert!(matches!(
        client.update_fav_folders(&session, 100, &[], &[]).await,
        Err(BiliError::InvalidInput(_))
    ));
    let mut bad_dm = DanmakuPostRequest::scroll(100, 200, 1000, "hi");
    bad_dm.mode = 9;
    assert!(matches!(
        client.post_danmaku(&session, &bad_dm).await,
        Err(BiliError::InvalidInput(_))
    ));
    bad_dm.mode = 1;
    bad_dm.message = "   ".to_string();
    assert!(matches!(
        client.post_danmaku(&session, &bad_dm).await,
        Err(BiliError::InvalidInput(_))
    ));

    Mock::given(method("POST"))
        .and(path("/x/web-interface/archive/like"))
        .and(body_string_contains("aid=12345"))
        .and(body_string_contains("like=1"))
        .and(body_string_contains("csrf=csrf_jct_77"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/web-interface/archive/like/triple"))
        .and(body_string_contains("aid=12345"))
        .and(body_string_contains("csrf=csrf_jct_77"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "like": true, "coin": true, "fav": true, "multiply": 2 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/web-interface/coin/add"))
        .and(body_string_contains("multiply=2"))
        .and(body_string_contains("select_like=1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "like": true }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/v3/fav/folder/created/list-all"))
        .and(query_param("up_mid", "77"))
        .and(query_param("rid", "12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": [
                    { "id": 5501, "fid": 55, "mid": 77, "title": "默认收藏夹", "media_count": 12, "fav_state": 1, "attr": 0 },
                    { "id": 5502, "fid": 56, "mid": 77, "title": "Rust 学习", "media_count": 4, "fav_state": 0, "attr": 23 }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v3/fav/resource/deal"))
        .and(body_string_contains("add_media_ids=5502"))
        .and(body_string_contains("del_media_ids=5501"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "prompt": true }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v2/reply/add"))
        .and(body_string_contains("root=9001"))
        .and(body_string_contains("parent=9002"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "rpid": 9003,
                "root": 9001,
                "parent": 9002,
                "reply": {
                    "rpid": 9003,
                    "ctime": 1700005000,
                    "content": { "message": "赞同楼上观点" }
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v2/dm/post"))
        .and(body_string_contains("oid=88001"))
        .and(body_string_contains("mode=5"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "dmid": 6655443322u64 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/relation/modify"))
        .and(body_string_contains("fid=8888"))
        .and(body_string_contains("act=1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v2/reply/report"))
        .and(body_string_contains("rpid=9003"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    client.set_like(&session, 12345, true).await.expect("like");
    let triple = client
        .triple_action(&session, 12345)
        .await
        .expect("triple");
    assert!(triple.like && triple.coin && triple.fav);
    assert_eq!(triple.multiply, 2);

    let coin = client
        .add_coin(&session, 12345, 2, true)
        .await
        .expect("coin");
    assert!(coin.like);
    assert_eq!(coin.multiply, 2);

    let folders = client
        .list_fav_folders(&session, 77, Some(12345))
        .await
        .expect("fav folders");
    assert_eq!(folders.len(), 2);
    assert!(folders[0].fav_state);
    assert!(!folders[1].fav_state);

    let prompt = client
        .update_fav_folders(&session, 12345, &[5502], &[5501])
        .await
        .expect("update fav");
    assert!(prompt);

    let posted = client
        .post_comment(
            &session,
            &CommentPostRequest::video_reply(12345, 9001, 9002, "赞同楼上观点"),
        )
        .await
        .expect("post reply");
    assert_eq!(posted.rpid, 9003);
    assert_eq!(posted.root, 9001);
    assert_eq!(posted.parent, 9002);

    let dm_req = DanmakuPostRequest {
        aid: 12345,
        cid: 88001,
        message: "前方高能".to_string(),
        progress_ms: 42_500,
        mode: 5,
        color_rgb: 0x00FF_AA00,
        font_size: 25,
        pool: 0,
    };
    let dmid = client
        .post_danmaku(&session, &dm_req)
        .await
        .expect("post danmaku");
    assert_eq!(dmid, 6655443322u64);

    client
        .modify_relation(&session, 8888, RelationAction::Follow)
        .await
        .expect("follow");

    client
        .report_content(
            &session,
            &ReportRequest {
                target: ReportTarget::Comment {
                    oid: 12345,
                    rpid: 9003,
                    comment_type: 1,
                },
                reason_code: 4,
                detail: "垃圾广告".to_string(),
            },
        )
        .await
        .expect("report comment");

    // 12A Guest Draft Pool preservation round-trip (never auto-submits).
    let mut pool = GuestDraftPool::new();
    let comment_ctx = DraftContext::VideoComment { aid: 12345 };
    let dm_ctx = DraftContext::VideoDanmaku {
        aid: 12345,
        cid: 88001,
        progress_ms: 12_000,
        color_rgb: 0x00FF_FFFF,
        mode: 1,
    };
    let live_ctx = DraftContext::LiveChat { room_id: 778899 };

    assert!(pool.save_draft(comment_ctx.clone(), "第一版草稿", 1_000));
    assert!(pool.save_draft(comment_ctx.clone(), "修改后的评论草稿", 2_000));
    assert!(pool.save_draft(dm_ctx.clone(), "未发送弹幕", 2_100));
    assert!(pool.save_draft(live_ctx.clone(), "主播加油", 2_200));
    assert_eq!(pool.len(), 3);

    // Peek preserves draft; take restores it once for prefill without auto-submitting.
    assert_eq!(
        pool.peek_draft(&comment_ctx).map(|d| d.text.as_str()),
        Some("修改后的评论草稿")
    );
    let restored = pool.take_draft(&comment_ctx).expect("take comment draft");
    assert_eq!(restored.text, "修改后的评论草稿");
    assert_eq!(restored.saved_at_ms, 2_000);
    assert!(pool.peek_draft(&comment_ctx).is_none());

    // Saving blank text clears existing draft.
    assert!(!pool.save_draft(dm_ctx.clone(), "   ", 3_000));
    assert!(pool.peek_draft(&dm_ctx).is_none());
    assert_eq!(pool.len(), 1);

    pool.clear_all();
    assert!(pool.is_empty());
}

// ---------- 3. Slice 4: Notification Center & Private Messages ----------

#[tokio::test]
async fn message_unread_feeds_and_dm_flows_work_offline() {
    let server = MockServer::start().await;
    let client = MessageClient::with_base_url(server.uri()).expect("message client");
    let session = make_auth_session(88);

    Mock::given(method("GET"))
        .and(path("/x/msgfeed/unread"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "reply": 3, "like": 12, "at": 1, "sys_msg": 2 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/msgfeed/reply"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "cursor": { "id": 500, "time": 1700010000, "is_end": false },
                "items": [
                    {
                        "id": 501,
                        "reply_time": 1700010500,
                        "user": { "mid": 3001, "nickname": "回复者A", "avatar": "https://i0.hdslb.com/bfs/face/a.jpg" },
                        "item": { "source_content": "这个架构太稳了", "title": "原视频标题", "uri": "https://www.bilibili.com/video/BV1test" }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/msgfeed/like"))
        .and(query_param("id", "500"))
        .and(query_param("like_time", "1700010000"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "latest": {
                    "items": [
                        {
                            "id": 601,
                            "like_time": 1700011000,
                            "counts": 5,
                            "users": [{ "mid": 3002, "nickname": "点赞者B", "avatar": "https://i0.hdslb.com/bfs/face/b.jpg" }],
                            "item": { "title": "我的评论内容", "uri": "https://www.bilibili.com/video/BV1test" }
                        }
                    ]
                },
                "total": {
                    "cursor": { "id": 600, "time": 1700009000, "is_end": true },
                    "items": []
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/msgfeed/at"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "cursor": { "id": 700, "time": 1700012000, "is_end": true },
                "items": [
                    {
                        "id": 701,
                        "at_time": 1700012000,
                        "user": { "mid": 3003, "nickname": "提及者C", "avatar": "https://i0.hdslb.com/bfs/face/c.jpg" },
                        "item": { "source_content": "@岚客户端 快来看", "title": "动态标题", "uri": "https://t.bilibili.com/701" }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/session_svr/v1/session_svr/get_sessions"))
        .and(query_param("size", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "session_list": [
                    {
                        "talker_id": 4001,
                        "session_type": 1,
                        "unread_count": 2,
                        "last_msg": {
                            "content": "{\"content\":\"晚上一起联调\"}",
                            "timestamp": 1700020000,
                            "msg_seqno": 99
                        }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/svr_sync/v1/svr_sync/fetch_session_msgs"))
        .and(query_param("talker_id", "4001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "messages": [
                    {
                        "msg_key": 77001,
                        "msg_seqno": 99,
                        "sender_uid": 4001,
                        "receiver_id": 88,
                        "msg_type": 1,
                        "content": "{\"content\":\"晚上一起联调\"}",
                        "timestamp": 1700020000
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/web_im/v1/web_im/send_msg"))
        .and(body_string_contains("csrf=csrf_jct_88"))
        .and(body_string_contains("csrf_token=csrf_jct_88"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": { "msg_key": 88009911 }
        })))
        .mount(&server)
        .await;

    let unread = client.fetch_unread(&session).await.expect("unread");
    assert_eq!(unread.reply, 3);
    assert_eq!(unread.like, 12);
    assert_eq!(unread.at, 1);
    assert_eq!(unread.sys_msg, 2);
    assert_eq!(unread.total(), 18);

    let replies = client
        .fetch_feed(&session, MessageFeedKind::Reply, None, None)
        .await
        .expect("replies");
    assert_eq!(replies.items.len(), 1);
    assert_eq!(replies.items[0].summary, "这个架构太稳了");
    assert!(!replies.is_end);

    let likes = client
        .fetch_feed(
            &session,
            MessageFeedKind::Like,
            Some(500),
            Some(1_700_010_000),
        )
        .await
        .expect("likes");
    assert_eq!(likes.items.len(), 1);
    assert_eq!(likes.items[0].counts, 5);
    assert!(likes.is_end);

    let ats = client
        .fetch_feed(&session, MessageFeedKind::At, None, None)
        .await
        .expect("ats");
    assert_eq!(ats.items.len(), 1);
    assert_eq!(ats.items[0].sender_name, "提及者C");

    let sessions = client
        .fetch_dm_sessions(&session, 20)
        .await
        .expect("dm sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].talker_id, 4001);
    assert_eq!(sessions[0].last_msg_content, "晚上一起联调");

    let msgs = client
        .fetch_dm_messages(&session, 4001, 20)
        .await
        .expect("dm msgs");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].content, "晚上一起联调");

    let msg_key = client
        .send_dm_text(&session, 4001, 88, "收到，马上就位", "DEV-UUID-1")
        .await
        .expect("send dm");
    assert_eq!(msg_key, 88009911);
}

// ---------- 4. Slice 5: Library (History, OGV Bangumi, Favorites) ----------

#[tokio::test]
async fn library_history_ogv_bangumi_and_favorites_work_offline() {
    let server = MockServer::start().await;
    let client = LibraryClient::with_base_url(server.uri()).expect("library client");
    let session = make_auth_session(99);

    Mock::given(method("GET"))
        .and(path("/x/web-interface/history/cursor"))
        .and(query_param("ps", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "cursor": { "max": 5566, "view_at": 1700030000, "ps": 20 },
                "list": [
                    {
                        "title": "Makepad 渲染管线解析",
                        "cover": "http://i0.hdslb.com/bfs/archive/h1.jpg",
                        "author_name": "图形学UP",
                        "author_mid": 2024,
                        "progress": 320,
                        "duration": 900,
                        "view_at": 1700030500,
                        "badge": "",
                        "history": { "oid": 170001, "bvid": "BV1hist001", "cid": 33001, "business": "archive" }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v2/history/delete"))
        .and(body_string_contains("kid=archive_170001"))
        .and(body_string_contains("csrf=csrf_jct_99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/x/v2/history/clear"))
        .and(body_string_contains("csrf=csrf_jct_99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/space/bangumi/follow/list"))
        .and(query_param("vmid", "99"))
        .and(query_param("follow_status", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "pn": 1,
                "ps": 15,
                "total": 20,
                "list": [
                    {
                        "season_id": 44556,
                        "media_id": 28234,
                        "title": "葬送的芙莉莲",
                        "cover": "https://i0.hdslb.com/bfs/bangumi/frieren.jpg",
                        "badge": "会员专享",
                        "progress": "看到第12话 10:20",
                        "total_count": 28,
                        "is_finish": 1,
                        "follow_status": 2,
                        "new_ep": { "index_show": "全28话" }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/pgc/view/web/season"))
        .and(query_param("season_id", "44556"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "result": {
                "season_id": 44556,
                "media_id": 28234,
                "title": "葬送的芙莉莲",
                "cover": "https://i0.hdslb.com/bfs/bangumi/frieren.jpg",
                "evaluate": "打倒魔王之后的旅途故事",
                "badge": "独家",
                "rating": { "score": 9.9, "count": 210000 },
                "episodes": [
                    {
                        "id": 780001,
                        "aid": 990001,
                        "cid": 110001,
                        "bvid": "BV1ep0001",
                        "title": "1",
                        "long_title": "冒险的终点",
                        "badge": "",
                        "duration": 1440000
                    },
                    {
                        "id": 780002,
                        "aid": 990002,
                        "cid": 110002,
                        "bvid": "BV1ep0002",
                        "title": "2",
                        "long_title": "没必要是魔法",
                        "badge": "会员",
                        "duration": 1440000
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/v3/fav/resource/list"))
        .and(query_param("media_id", "5501"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "has_more": false,
                "info": { "id": 5501, "title": "默认收藏夹", "media_count": 1 },
                "medias": [
                    {
                        "id": 170001,
                        "bvid": "BV1fav001",
                        "title": "Zig 内存安全实战",
                        "cover": "https://i0.hdslb.com/bfs/archive/z1.jpg",
                        "duration": 640,
                        "upper": { "mid": 5005, "name": "系统编程UP" },
                        "cnt_info": { "play": 88000 },
                        "fav_time": 1700040000
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    let history = client
        .fetch_history(&session, 0, 0, 20)
        .await
        .expect("history");
    assert_eq!(history.items.len(), 1);
    assert_eq!(history.items[0].kid, "archive_170001");
    assert!(history.has_more);

    client
        .delete_history_item(&session, &history.items[0].kid)
        .await
        .expect("delete history");
    client.clear_history(&session).await.expect("clear history");

    let bangumi = client
        .fetch_bangumi_follow(&session, 99, BangumiFollowStatus::Watching, 1, 15)
        .await
        .expect("bangumi follow");
    assert_eq!(bangumi.items.len(), 1);
    assert_eq!(bangumi.items[0].season_id, 44556);
    assert!(bangumi.items[0].is_finish);
    assert!(bangumi.has_more);

    let season = client
        .fetch_ogv_season(Some(&session), 44556)
        .await
        .expect("ogv season");
    assert_eq!(season.title, "葬送的芙莉莲");
    assert_eq!(season.rating_score, Some(9.9));
    assert_eq!(season.episodes.len(), 2);
    assert_eq!(season.episodes[1].ep_id, 780002);
    assert_eq!(season.episodes[1].long_title, "没必要是魔法");

    let fav = client
        .fetch_fav_media(Some(&session), 5501, 1, 20)
        .await
        .expect("fav media");
    assert_eq!(fav.folder_title, "默认收藏夹");
    assert_eq!(fav.items.len(), 1);
    assert_eq!(fav.items[0].bvid, "BV1fav001");
}

// ---------- 5. Slice 5: Background Audio Queue & 3s Soft-Suspend ----------

#[test]
fn audio_queue_sleep_timer_and_3s_soft_suspend_state_machine() {
    let mut ctrl = AudioQueueController::new();
    assert!(ctrl.is_empty());

    ctrl.enqueue(sample_track(1));
    ctrl.enqueue(sample_track(2));
    ctrl.enqueue(sample_track(3));
    assert_eq!(ctrl.current_index(), Some(0));
    assert!(!ctrl.is_playing());

    assert!(ctrl.toggle_play());
    assert!(ctrl.is_playing());
    assert!(ctrl.is_actively_outputting_audio());

    // Queue navigation.
    assert_eq!(ctrl.next().map(|t| t.cid), Some(1002));
    assert_eq!(ctrl.prev().map(|t| t.cid), Some(1001));

    // Bluetooth disconnect enters 3s soft-suspend countdown window.
    let suspended = ctrl.on_audio_route_disconnected(
        10_000,
        AudioInterruptionReason::BluetoothDisconnected,
    );
    assert_eq!(
        suspended,
        SoftSuspendState::Suspended {
            started_at_ms: 10_000,
            deadline_ms: 10_000 + SOFT_SUSPEND_WINDOW_MS,
            reason: AudioInterruptionReason::BluetoothDisconnected,
        }
    );
    assert!(!ctrl.is_actively_outputting_audio());
    assert_eq!(ctrl.soft_suspend_remaining_ms(10_000), 3_000);
    assert_eq!(ctrl.soft_suspend_remaining_ms(11_250), 1_750);
    assert_eq!(ctrl.soft_suspend_remaining_ms(12_999), 1);

    // Early resume within 3s window cancels countdown and resumes immediately.
    assert!(ctrl.resume_from_soft_suspend(11_500));
    assert_eq!(ctrl.soft_suspend_state(), SoftSuspendState::Active);
    assert!(ctrl.is_playing());
    assert!(ctrl.is_actively_outputting_audio());

    // Disconnect again and let 3s window expire via deterministic tick().
    ctrl.on_audio_route_disconnected(20_000, AudioInterruptionReason::HeadphonesUnplugged);
    let mid_tick = ctrl.tick(22_999);
    assert!(!mid_tick.soft_suspend_timed_out);
    assert_eq!(ctrl.soft_suspend_remaining_ms(22_999), 1);

    let expire_tick = ctrl.tick(23_000);
    assert!(expire_tick.soft_suspend_timed_out);
    assert_eq!(ctrl.soft_suspend_state(), SoftSuspendState::PausedByTimeout);
    assert!(!ctrl.is_playing());
    assert_eq!(ctrl.soft_suspend_remaining_ms(23_000), 0);

    // Resuming after timeout pause restores active playback.
    assert!(ctrl.resume_from_soft_suspend(25_000));
    assert!(ctrl.is_playing());
    assert_eq!(ctrl.soft_suspend_state(), SoftSuspendState::Active);

    // Sleep timer: AfterCurrentTrack stops playback when current track finishes.
    ctrl.set_sleep_timer(SleepTimer::AfterCurrentTrack);
    assert!(ctrl.on_track_finished().is_none());
    assert!(!ctrl.is_playing());
    assert_eq!(ctrl.sleep_timer(), SleepTimer::Off);

    // Sleep timer: UntilEpochMs pauses on deterministic tick().
    assert!(ctrl.toggle_play());
    ctrl.set_sleep_timer(SleepTimer::UntilEpochMs(50_000));
    assert!(!ctrl.tick(49_999).sleep_timer_expired);
    assert!(ctrl.is_playing());
    assert!(ctrl.tick(50_000).sleep_timer_expired);
    assert!(!ctrl.is_playing());
    assert_eq!(ctrl.sleep_timer(), SleepTimer::Off);

    // play_now deduplicates existing track and remove keeps current_index valid.
    let reused_idx = ctrl.play_now(sample_track(2));
    assert_eq!(reused_idx, 1);
    assert_eq!(ctrl.len(), 3);
    assert!(ctrl.remove(0).is_some());
    assert_eq!(ctrl.current_index(), Some(0));
    assert_eq!(ctrl.current_track().map(|t| t.cid), Some(1002));
}

// ---------- 6. Slice 5: Offline DASH Cache Manager ----------

#[test]
fn offline_cache_lifecycle_persistence_and_cleanup() {
    let tmp = TempDirGuard::new("offline-cache");
    let mut cache = OfflineCacheManager::open(tmp.path()).expect("open cache");

    // Path traversal protection.
    assert!(matches!(
        cache.enqueue("../escape", 1, "bad", "up", "1080P", 100),
        Err(BiliError::InvalidInput(_))
    ));

    let entry = cache
        .enqueue("BV1offline01", 9001, "离线测试视频", "测试UP", "1080P 高码率", 4096)
        .expect("enqueue 1");
    assert_eq!(entry.state, OfflineTaskState::Queued);

    cache
        .enqueue("BV1offline02", 9002, "进行中视频", "测试UP2", "720P", 8192)
        .expect("enqueue 2");

    cache
        .record_progress("BV1offline01", 9001, 2048, 4096)
        .expect("progress 1");
    assert_eq!(
        cache.get("BV1offline01", 9001).map(|e| &e.state),
        Some(&OfflineTaskState::Downloading)
    );

    cache.pause("BV1offline01", 9001).expect("pause 1");
    assert_eq!(
        cache.get("BV1offline01", 9001).map(|e| &e.state),
        Some(&OfflineTaskState::Paused)
    );

    cache.resume("BV1offline01", 9001).expect("resume 1");
    assert_eq!(
        cache.get("BV1offline01", 9001).map(|e| &e.state),
        Some(&OfflineTaskState::Downloading)
    );

    cache
        .record_progress("BV1offline02", 9002, 1024, 8192)
        .expect("progress 2");

    let video_payload = b"FAKE_FTYP_MOOV_VIDEO_M4S_BYTES";
    let audio_payload = b"FAKE_AUDIO_M4S_BYTES";
    let dm_xml = b"<i><d p=\"1.0,1,25,16777215,1700000000,0,abc,1\">hello</d></i>";

    let completed_paths = cache
        .mark_completed("BV1offline01", 9001, video_payload, audio_payload)
        .expect("mark completed");
    let dm_path = cache
        .save_danmaku("BV1offline01", 9001, dm_xml)
        .expect("save danmaku");
    assert!(completed_paths.video_path.is_file());
    assert!(completed_paths.audio_path.is_file());
    assert!(dm_path.is_file());

    // Reopen cache from manifest.json to verify atomic persistence.
    let reloaded = OfflineCacheManager::open(tmp.path()).expect("reopen cache");
    let summary = reloaded.storage_summary();
    let expected_completed = (video_payload.len() + audio_payload.len()) as u64;
    assert_eq!(summary.completed_count, 1);
    assert_eq!(summary.completed_bytes, expected_completed);
    assert_eq!(summary.active_count, 1);
    assert_eq!(summary.in_progress_bytes, 1024);

    let resolved = reloaded
        .resolve_offline_files("BV1offline01", 9001)
        .expect("resolve completed files");
    assert_eq!(fs::read(&resolved.video_path).expect("read video"), video_payload);
    assert_eq!(fs::read(&resolved.audio_path).expect("read audio"), audio_payload);
    assert_eq!(
        fs::read(resolved.danmaku_path.expect("danmaku path")).expect("read dm"),
        dm_xml
    );
    assert!(reloaded.resolve_offline_files("BV1offline02", 9002).is_none());

    // Cancel and delete removes both index entry and local files.
    let mut mutable = reloaded;
    assert!(mutable
        .cancel_and_delete("BV1offline01", 9001)
        .expect("cancel delete"));
    assert!(mutable.get("BV1offline01", 9001).is_none());
    assert!(!resolved.video_path.exists());
    assert!(!resolved.audio_path.exists());
}

// ---------- 7. Slice 5: Live Room Client & Zig Brotli/Zlib Pipeline ----------

#[tokio::test]
async fn live_client_framing_and_zig_brotli_zlib_packet_pipeline() {
    let server = MockServer::start().await;
    let client = LiveClient::with_base_url(server.uri()).expect("live client");

    Mock::given(method("GET"))
        .and(path("/xlive/web-room/v1/index/getInfoByRoom"))
        .and(query_param("room_id", "21452505"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "room_info": {
                    "room_id": 21452505,
                    "uid": 349991143,
                    "title": "夜间代码实况",
                    "area_name": "学习",
                    "online": 15420,
                    "live_status": 1,
                    "keyframe": "http://i0.hdslb.com/bfs/live/kf.jpg",
                    "cover": "https://i0.hdslb.com/bfs/live/cover.jpg"
                },
                "anchor_info": {
                    "base_info": { "uname": "岚直播测试主播" }
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/xlive/web-room/v1/index/getDanmuInfo"))
        .and(query_param("id", "21452505"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "token": "live_ws_token_xyz",
                "host_list": [
                    { "host": "broadcastlv.chat.bilibili.com", "port": 2243, "wss_port": 443, "ws_port": 2244 }
                ]
            }
        })))
        .mount(&server)
        .await;

    let info = client
        .fetch_room_info(None, 21452505)
        .await
        .expect("room info");
    assert_eq!(info.room_id, 21452505);
    assert_eq!(info.title, "夜间代码实况");
    assert_eq!(info.uname, "岚直播测试主播");
    assert_eq!(info.live_status, 1);

    let danmu_info = client
        .fetch_danmu_info(None, 21452505)
        .await
        .expect("danmu info");
    assert_eq!(danmu_info.token, "live_ws_token_xyz");
    assert_eq!(danmu_info.host_list.len(), 1);
    assert_eq!(danmu_info.host_list[0].wss_port, 443);

    // Verify 16-byte BE auth and heartbeat frames round-trip via Zig LivePacketCodec.
    let auth_pkt = build_auth_packet(21452505, 88, &danmu_info.token, "BUVID-TEST-001");
    assert!(auth_pkt.len() > LIVE_HEADER_LEN);
    assert_eq!(
        u32::from_be_bytes([auth_pkt[0], auth_pkt[1], auth_pkt[2], auth_pkt[3]]) as usize,
        auth_pkt.len()
    );
    assert_eq!(
        u16::from_be_bytes([auth_pkt[4], auth_pkt[5]]) as usize,
        LIVE_HEADER_LEN
    );
    assert_eq!(
        u32::from_be_bytes([auth_pkt[8], auth_pkt[9], auth_pkt[10], auth_pkt[11]]),
        LIVE_OP_AUTH
    );
    let auth_decoded = LivePacketCodec::decode(&auth_pkt).expect("zig decode auth pkt");
    assert_eq!(auth_decoded.len(), 1);
    let auth_json: Value = serde_json::from_slice(&auth_decoded[0].body).expect("auth json");
    assert_eq!(auth_json["protover"], 3);
    assert_eq!(auth_json["roomid"], 21452505);
    assert_eq!(auth_json["key"], "live_ws_token_xyz");

    let hb_pkt = build_heartbeat_packet();
    let hb_decoded = LivePacketCodec::decode(&hb_pkt).expect("zig decode hb pkt");
    assert_eq!(hb_decoded.len(), 1);
    assert_eq!(hb_decoded[0].op, LIVE_OP_HEARTBEAT);

    // Decode op=3 Popularity (proto_ver=1 BE u32) & op=8 HeartbeatAck.
    let pop_frame = LivePacketCodec::encode(1, LIVE_OP_HEARTBEAT_REPLY, 1, &123_456u32.to_be_bytes())
        .expect("encode popularity");
    assert_eq!(
        decode_live_ws_frame(&pop_frame).expect("decode popularity"),
        vec![LiveRoomEvent::Popularity(123_456)]
    );

    let ack_frame = LivePacketCodec::encode(1, LIVE_OP_AUTH_REPLY, 1, b"{\"code\":0}")
        .expect("encode ack");
    assert_eq!(
        decode_live_ws_frame(&ack_frame).expect("decode ack"),
        vec![LiveRoomEvent::HeartbeatAck]
    );

    // Decode proto_ver=0 plain DANMU_MSG.
    let danmu_json = json!({
        "cmd": "DANMU_MSG",
        "info": [
            [0, 1, 25, 16776960, 1700050000123i64],
            "Zig Brotli 稳如泰山",
            [5050, "观众一号"],
            [12, "岚粉牌"]
        ]
    })
    .to_string();
    let plain_frame =
        LivePacketCodec::encode(0, LIVE_OP_COMMAND, 2, danmu_json.as_bytes()).expect("plain dm");
    let plain_events = decode_live_ws_frame(&plain_frame).expect("decode plain dm");
    assert_eq!(
        plain_events,
        vec![LiveRoomEvent::DanmuMsg {
            uid: 5050,
            uname: "观众一号".to_string(),
            text: "Zig Brotli 稳如泰山".to_string(),
            color_rgb: 16_776_960,
            timestamp_ms: 1_700_050_000_123,
            medal_name: Some("岚粉牌".to_string()),
            medal_level: 12,
        }]
    );

    // Decode proto_ver=2 Zlib compressed multi-packet batch.
    let interact_json = json!({
        "cmd": "INTERACT_WORD",
        "data": { "uid": 6060, "uname": "路人甲", "msg_type": 1, "timestamp": 1700050100 }
    })
    .to_string();
    let gift_json = json!({
        "cmd": "SEND_GIFT",
        "data": { "uid": 6061, "uname": "金主乙", "giftName": "小心心", "num": 5, "price": 100, "coin_type": "silver" }
    })
    .to_string();
    let watched_json = json!({
        "cmd": "WATCHED_CHANGE",
        "data": { "num": 4321, "text_small": "4321" }
    })
    .to_string();

    let mut zlib_batch = Vec::new();
    zlib_batch.extend_from_slice(
        &LivePacketCodec::encode(0, LIVE_OP_COMMAND, 1, interact_json.as_bytes()).expect("p1"),
    );
    zlib_batch.extend_from_slice(
        &LivePacketCodec::encode(0, LIVE_OP_COMMAND, 2, gift_json.as_bytes()).expect("p2"),
    );
    zlib_batch.extend_from_slice(
        &LivePacketCodec::encode(0, LIVE_OP_COMMAND, 3, watched_json.as_bytes()).expect("p3"),
    );
    let z_payload = zlib_stored(&zlib_batch);
    let z_frame = LivePacketCodec::encode(2, LIVE_OP_COMMAND, 10, &z_payload).expect("z frame");
    let z_events = decode_live_ws_frame(&z_frame).expect("decode zlib batch");
    assert_eq!(z_events.len(), 3);
    assert!(matches!(z_events[0], LiveRoomEvent::InteractWord { uid: 6060, .. }));
    assert!(matches!(z_events[1], LiveRoomEvent::SendGift { num: 5, .. }));
    assert!(matches!(z_events[2], LiveRoomEvent::WatchedChange { num: 4321, .. }));

    // Decode proto_ver=3 vendored Brotli multi-packet batch end-to-end through Zig!
    let rank_json = json!({
        "cmd": "ONLINE_RANK_COUNT",
        "data": { "count": 987 }
    })
    .to_string();
    let mut br_batch = Vec::new();
    br_batch.extend_from_slice(
        &LivePacketCodec::encode(0, LIVE_OP_COMMAND, 21, danmu_json.as_bytes()).expect("br p1"),
    );
    br_batch.extend_from_slice(
        &LivePacketCodec::encode(0, LIVE_OP_COMMAND, 22, rank_json.as_bytes()).expect("br p2"),
    );
    let br_payload = brotli_uncompressed(&br_batch);
    let br_frame = LivePacketCodec::encode(3, LIVE_OP_COMMAND, 99, &br_payload).expect("br frame");
    let br_events = decode_live_ws_frame(&br_frame).expect("decode brotli proto_ver=3 batch");
    assert_eq!(br_events.len(), 2);
    assert!(matches!(br_events[0], LiveRoomEvent::DanmuMsg { uid: 5050, .. }));
    assert_eq!(br_events[1], LiveRoomEvent::OnlineRankCount { count: 987 });
}

// ---------- 8. Slice 5: 8-Category Settings Store ----------

#[test]
fn settings_store_defaults_partial_json_roundtrip_and_zero_middle_dots() {
    let tmp = TempDirGuard::new("settings");
    let path = tmp.path().join("lan_settings.json");

    // Non-existent file loads clean defaults.
    let defaults = SettingsStore::load_or_default(&path).expect("load default");
    assert!(defaults.turnstile_3d);
    assert!(defaults.bt_disconnect_soft_suspend);
    assert!(defaults.guest_draft_preserve_12a);
    assert!(defaults.close_video_minimizes_to_bar);
    assert!(defaults.mini_bar_live_video_preview);
    assert_eq!(defaults.font_scale_pct, 100);
    assert_eq!(defaults.max_concurrent_downloads, 2);

    // Partial forward/backward-compatible JSON fills defaults and clamps out-of-range values.
    fs::write(
        &path,
        r#"{
            "turnstile_3d": false,
            "font_scale_pct": 220,
            "av_sync_offset_ms": -900,
            "native_bridge_mode": "AndroidNdkMediaCodec",
            "codec_priority": "HevcFirst",
            "default_discover_channel": "Live",
            "dynamic_default_filter": "Video",
            "max_concurrent_downloads": 9,
            "future_unknown_toggle": true
        }"#,
    )
    .expect("write partial json");

    let loaded = SettingsStore::load_or_default(&path).expect("load partial");
    assert!(!loaded.turnstile_3d);
    assert!(loaded.launch_stagger); // preserved from default
    assert!(loaded.guest_draft_preserve_12a); // preserved from default
    assert_eq!(loaded.font_scale_pct, 150); // clamped
    assert_eq!(loaded.av_sync_offset_ms, -500); // clamped
    assert_eq!(loaded.native_bridge_mode, NativeBridgeMode::AndroidNdkMediaCodec);
    assert_eq!(loaded.codec_priority, CodecPriority::HevcFirst);
    assert_eq!(loaded.default_discover_channel, DiscoverChannel::Live);
    assert_eq!(loaded.dynamic_default_filter, DynamicFeedFilter::Video);
    assert_eq!(loaded.max_concurrent_downloads, 3); // clamped

    // Atomic save + reload round-trip.
    let customized = LanSettings {
        reduce_motion_override: true,
        preferred_quality_qn: 112,
        isolate_recommend_account: true,
        cache_quota_mb: 4096,
        ..LanSettings::default()
    };
    SettingsStore::save(&path, &customized).expect("atomic save");

    let roundtripped = SettingsStore::load_or_default(&path).expect("reload saved");
    assert_eq!(roundtripped, customized);

    // Verify all 8 categories exist in exact order with zero U+00B7 middle dots.
    let descriptors = SettingsStore::category_descriptors();
    assert_eq!(descriptors.len(), 8);
    for (idx, meta) in descriptors.iter().enumerate() {
        assert_eq!(meta.category, SettingsCategory::ALL[idx]);
        assert!(!meta.title.is_empty());
        assert!(!meta.subtitle.is_empty());
        assert!(!meta.title.contains('\u{00B7}'));
        assert!(!meta.subtitle.contains('\u{00B7}'));
    }
    // The 「开发者」 engineering category is always pinned last.
    assert_eq!(descriptors[7].category, SettingsCategory::Developer);
    assert_eq!(SettingsCategory::ALL[7], SettingsCategory::Developer);
}
