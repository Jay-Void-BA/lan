// Offline wiremock tests for Slice 7A SpaceClient (account info, relation stat, archives, dynamics, seasons/series).
// SPDX-License-Identifier: GPL-3.0-only

use bili_core::{BiliError, SpaceClient, SpaceSort};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mount_wbi_nav_keys(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -101,
            "message": "账号未登录",
            "data": {
                "isLogin": false,
                "wbi_img": {
                    "img_url": "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png",
                    "sub_url": "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png"
                }
            }
        })))
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetch_account_info_and_relation_stat_work_offline() {
    let server = MockServer::start().await;
    mount_wbi_nav_keys(&server).await;

    Mock::given(method("GET"))
        .and(path("/x/space/wbi/acc/info"))
        .and(query_param("mid", "12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "0",
            "data": {
                "mid": 12345,
                "name": "岚测试UP",
                "face": "//i0.hdslb.com/bfs/face/test.jpg",
                "sign": "欢迎来到空间",
                "level": 6,
                "sex": "保密",
                "official": {
                    "title": "知名科技UP主"
                },
                "fans_badge": "",
                "live_room": {
                    "roomid": 888999,
                    "title": "Rust 直播写代码",
                    "liveStatus": 1
                },
                "is_followed": true
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/relation/stat"))
        .and(query_param("vmid", "12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "0",
            "data": {
                "mid": 12345,
                "following": 42,
                "follower": 98765,
                "whisper": 1,
                "black": 2
            }
        })))
        .mount(&server)
        .await;

    let client = SpaceClient::with_base_url(server.uri()).expect("space client");
    let info = client.fetch_account_info(12345).await.expect("account info");
    assert_eq!(info.mid, 12345);
    assert_eq!(info.name, "岚测试UP");
    assert_eq!(
        info.face,
        "https://i0.hdslb.com/bfs/face/test.jpg@480w_300h_1c.jpg"
    );
    assert_eq!(info.level, 6);
    assert_eq!(info.official_title, "知名科技UP主");
    assert_eq!(info.live_room_id, 888999);
    assert_eq!(info.live_title, "Rust 直播写代码");
    assert_eq!(info.live_status, 1);
    assert!(info.is_followed);

    let stat = client
        .fetch_relation_stat(12345)
        .await
        .expect("relation stat");
    assert_eq!(stat.mid, 12345);
    assert_eq!(stat.following, 42);
    assert_eq!(stat.follower, 98765);
    assert_eq!(stat.whisper, 1);
    assert_eq!(stat.black, 2);
}

#[tokio::test]
async fn fetch_archives_sends_click_sort_keyword_and_wbi_signature() {
    let server = MockServer::start().await;
    mount_wbi_nav_keys(&server).await;

    Mock::given(method("GET"))
        .and(path("/x/space/wbi/arc/search"))
        .and(query_param("mid", "12345"))
        .and(query_param("order", "click"))
        .and(query_param("keyword", "rust"))
        .and(query_param("pn", "2"))
        .and(query_param("ps", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": {
                    "vlist": [
                        {
                            "bvid": "BV1space0001",
                            "aid": 10001,
                            "title": "Rust 异步实战",
                            "pic": "//i0.hdslb.com/bfs/archive/rust.jpg",
                            "author": "岚测试UP",
                            "mid": 12345,
                            "length": "12:34",
                            "play": 54321,
                            "comment": 128,
                            "created": 1700000100,
                            "description": "硬核教程",
                            "is_union_video": 1,
                            "is_charge_video": 0
                        }
                    ]
                },
                "page": {
                    "pn": 2,
                    "ps": 20,
                    "count": 41
                }
            }
        })))
        .mount(&server)
        .await;

    let client = SpaceClient::with_base_url(server.uri()).expect("space client");
    let page = client
        .fetch_archives(12345, SpaceSort::Click, Some(" rust "), 2, 20)
        .await
        .expect("archives page");

    assert_eq!(page.page, 2);
    assert_eq!(page.page_size, 20);
    assert_eq!(page.total, 41);
    assert_eq!(page.items.len(), 1);
    let item = &page.items[0];
    assert_eq!(item.bvid, "BV1space0001");
    assert_eq!(item.aid, 10001);
    assert_eq!(
        item.pic,
        "https://i0.hdslb.com/bfs/archive/rust.jpg@480w_300h_1c.jpg"
    );
    assert_eq!(item.play, 54321);
    assert!(item.is_union_video);
    assert!(!item.is_charge_video);

    let requests = server.received_requests().await.expect("received requests");
    let arc_req = requests
        .iter()
        .find(|req| req.url.path() == "/x/space/wbi/arc/search")
        .expect("archive request captured");
    let query: std::collections::HashMap<_, _> = arc_req.url.query_pairs().into_owned().collect();
    assert!(query.get("w_rid").is_some_and(|v| v.len() == 32));
    assert!(query.get("wts").is_some_and(|v| !v.is_empty()));
}

#[tokio::test]
async fn fetch_dynamics_supports_pagination_offset() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-dynamic/v1/feed/space"))
        .and(query_param("host_mid", "12345"))
        .and(query_param("offset", "cursor_page_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "offset": "cursor_page_2",
                "has_more": true,
                "items": [
                    {
                        "id_str": "990001",
                        "type": "DYNAMIC_TYPE_AV",
                        "modules": {
                            "module_author": {
                                "name": "岚测试UP",
                                "mid": 12345,
                                "face": "//i0.hdslb.com/bfs/face/test.jpg",
                                "pub_action": "投稿了视频",
                                "pub_ts": 1700001234
                            },
                            "module_dynamic": {
                                "desc": { "text": "新视频上线" },
                                "major": {
                                    "archive": {
                                        "bvid": "BV1dyn0001",
                                        "title": "动态视频标题",
                                        "cover": "//i0.hdslb.com/bfs/archive/dyn.jpg"
                                    }
                                }
                            }
                        }
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    let client = SpaceClient::with_base_url(server.uri()).expect("space client");
    let page = client
        .fetch_dynamics(12345, Some("cursor_page_1"))
        .await
        .expect("space dynamics");

    assert!(page.has_more);
    assert_eq!(page.offset.as_deref(), Some("cursor_page_2"));
    assert_eq!(page.items.len(), 1);
    let item = &page.items[0];
    assert_eq!(item.id_str, "990001");
    assert_eq!(item.author_name, "岚测试UP");
    assert_eq!(item.author_mid, 12345);
    assert_eq!(item.text, "新视频上线");
    assert_eq!(item.bvid, "BV1dyn0001");
    assert_eq!(
        item.archive_cover,
        "https://i0.hdslb.com/bfs/archive/dyn.jpg@480w_300h_1c.jpg"
    );
}

#[tokio::test]
async fn fetch_seasons_series_parses_list_and_nested_items_lists() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-space/seasons_series_list"))
        .and(query_param("mid", "12345"))
        .and(query_param("page_num", "1"))
        .and(query_param("page_size", "10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": [
                    {
                        "id": 701,
                        "name": "Rust 入门合集",
                        "cover": "//i0.hdslb.com/bfs/archive/s701.jpg",
                        "total": 12,
                        "is_season": true,
                        "desc": "从零开始",
                        "recent_bvids": ["BV1a", "BV1b"]
                    }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/polymer/web-space/seasons_series_list"))
        .and(query_param("mid", "67890"))
        .and(query_param("page_num", "1"))
        .and(query_param("page_size", "10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "items_lists": {
                    "seasons_list": [
                        {
                            "meta": {
                                "season_id": 801,
                                "name": "合集A",
                                "cover": "//i0.hdslb.com/bfs/archive/s801.jpg",
                                "total": 4,
                                "description": "合集说明"
                            },
                            "archives": [
                                { "bvid": "BV1season1" }
                            ]
                        }
                    ],
                    "series_list": [
                        {
                            "meta": {
                                "series_id": 901,
                                "name": "系列B",
                                "cover": "//i0.hdslb.com/bfs/archive/s901.jpg",
                                "total": 2,
                                "description": "系列说明"
                            },
                            "archives": [
                                { "bvid": "BV1series1" }
                            ]
                        }
                    ]
                }
            }
        })))
        .mount(&server)
        .await;

    let client = SpaceClient::with_base_url(server.uri()).expect("space client");
    let flat = client
        .fetch_seasons_series(12345, 1, 10)
        .await
        .expect("flat seasons series");
    assert_eq!(flat.len(), 1);
    assert_eq!(flat[0].id, 701);
    assert!(flat[0].is_season);
    assert_eq!(flat[0].recent_bvids, vec!["BV1a", "BV1b"]);
    assert_eq!(
        flat[0].cover,
        "https://i0.hdslb.com/bfs/archive/s701.jpg@480w_300h_1c.jpg"
    );

    let nested = client
        .fetch_seasons_series(67890, 1, 10)
        .await
        .expect("nested seasons series");
    assert_eq!(nested.len(), 2);
    assert_eq!(nested[0].id, 801);
    assert!(nested[0].is_season);
    assert_eq!(nested[0].recent_bvids, vec!["BV1season1"]);
    assert_eq!(nested[1].id, 901);
    assert!(!nested[1].is_season);
    assert_eq!(nested[1].recent_bvids, vec!["BV1series1"]);
}

#[tokio::test]
async fn nonzero_api_error_code_and_zero_mid_are_rejected() {
    let server = MockServer::start().await;
    mount_wbi_nav_keys(&server).await;

    Mock::given(method("GET"))
        .and(path("/x/space/wbi/acc/info"))
        .and(query_param("mid", "404"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -404,
            "message": "啥都木有"
        })))
        .mount(&server)
        .await;

    let client = SpaceClient::with_base_url(server.uri()).expect("space client");
    let err = client
        .fetch_account_info(404)
        .await
        .expect_err("expected api error");
    assert!(matches!(err, BiliError::Api { code: -404, message } if message == "啥都木有"));

    let invalid = client
        .fetch_relation_stat(0)
        .await
        .expect_err("expected invalid input for mid=0");
    assert!(matches!(invalid, BiliError::InvalidInput(_)));
}
