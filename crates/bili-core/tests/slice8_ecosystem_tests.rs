// Offline wiremock & parser tests for Slice 8 daily-driver ecosystem APIs.
// SPDX-License-Identifier: GPL-3.0-only

use bili_core::api::ecosystem::{
    format_bv_share_text, parse_multi_search_results, parse_rich_comment_meta, parse_ugc_season,
    EcosystemClient, MultiSearchEntry, MultiSearchType, RelationListClient, WatchLaterClient,
};
use bili_core::session::{storage_key_for_sessdata, AccountSession};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn mock_session() -> AccountSession {
    let sess = "demo_sess".to_string();
    AccountSession {
        storage_key: storage_key_for_sessdata(&sess),
        mid: 10_248_096,
        uname: "lan_user".to_string(),
        face: "https://i0.hdslb.com/bfs/face/demo.jpg".to_string(),
        sess_data: sess,
        bili_jct: "demo_csrf".to_string(),
        dede_user_id: "10248096".to_string(),
        access_token: None,
        refresh_token: None,
        access_token_platform: None,
        web_refresh_token: None,
        updated_at_ms: 1_700_000_000_000,
    }
}

#[tokio::test]
async fn watchlater_list_add_remove_clear() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/x/v2/history/toview"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": [{
                    "aid": 101,
                    "bvid": "BV1WatchLater01",
                    "cid": 202,
                    "title": "OLED 排版深挖",
                    "pic": "//i0.hdslb.com/bfs/archive/wl.jpg",
                    "owner": { "mid": 77, "name": "岚实验室" },
                    "duration": 360,
                    "progress": 42,
                    "stat": { "view": 12000, "danmaku": 88 },
                    "add_at": 1767000000
                }]
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/v2/history/toview/add"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/v2/history/toview/del"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/x/v2/history/toview/clear"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"code": 0})))
        .mount(&server)
        .await;

    let client = WatchLaterClient::with_api_base(server.uri()).unwrap();
    let session = mock_session();
    let items = client.fetch_list(&session).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].bvid, "BV1WatchLater01");
    assert_eq!(items[0].owner_mid, 77);
    client.add(&session, "BV1WatchLater01").await.unwrap();
    client.remove(&session, 101).await.unwrap();
    client.clear(&session).await.unwrap();
}

#[tokio::test]
async fn relation_lists_followings_followers_blacks_and_tags() {
    let server = MockServer::start().await;
    let user_page = json!({
        "code": 0,
        "data": {
            "total": 1,
            "list": [{ "mid": 888, "uname": "测试UP", "face": "//i0.hdslb.com/f.jpg", "sign": "hi", "attribute": 2, "mtime": 1 }]
        }
    });
    for p in [
        "/x/relation/followings",
        "/x/relation/followers",
        "/x/relation/blacks",
    ] {
        Mock::given(method("GET"))
            .and(path(p))
            .respond_with(ResponseTemplate::new(200).set_body_json(user_page.clone()))
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/x/relation/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": [{ "tagid": -10, "name": "特别关注", "count": 5, "tip": "" }]
        })))
        .mount(&server)
        .await;

    let client = RelationListClient::with_api_base(server.uri()).unwrap();
    let session = mock_session();
    assert_eq!(client.fetch_followings(&session, 1, 1, 20).await.unwrap().items[0].mid, 888);
    assert_eq!(client.fetch_followers(&session, 1, 1, 20).await.unwrap().total, 1);
    assert_eq!(client.fetch_blacks(&session, 1, 20).await.unwrap().items[0].uname, "测试UP");
    let tags = client.fetch_tags(&session).await.unwrap();
    assert_eq!(tags[0].name, "特别关注");
}

#[tokio::test]
async fn ecosystem_related_ranking_weekly_and_precious() {
    let server = MockServer::start().await;
    let body = json!({
        "code": 0,
        "data": {
            "list": [{
                "bvid": "BV1Eco01",
                "aid": 9,
                "cid": 10,
                "title": "精选视频",
                "pic": "//i0.hdslb.com/p.jpg",
                "owner": { "mid": 5, "name": "UP" },
                "duration": 180,
                "stat": { "view": 50000, "danmaku": 321 },
                "rcmd_reason": { "content": "编辑精选" }
            }]
        }
    });
    Mock::given(method("GET"))
        .and(path("/x/web-interface/archive/related"))
        .and(query_param("bvid", "BV1Seed"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": body["data"]["list"].clone()
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/ranking/v2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body.clone()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/popular/series/one"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body.clone()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/x/web-interface/popular/precious"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;

    let client = EcosystemClient::with_api_base(server.uri()).unwrap();
    assert_eq!(client.fetch_related(None, "BV1Seed").await.unwrap()[0].bvid, "BV1Eco01");
    assert_eq!(client.fetch_ranking(None, 0).await.unwrap()[0].rcmd_reason, "编辑精选");
    assert_eq!(client.fetch_popular_series_one(None, 280).await.unwrap().len(), 1);
    assert_eq!(client.fetch_popular_precious(None).await.unwrap().len(), 1);
}

#[test]
fn multi_search_ugc_season_rich_comment_and_share_parsers() {
    let users = parse_multi_search_results(
        MultiSearchType::BiliUser,
        &json!({"data": {"result": [{"mid": 42, "uname": "<em class=\"keyword\">岚</em>", "fans": 999, "videos": 12, "level": 6}]}}),
    );
    assert!(matches!(&users[0], MultiSearchEntry::User(u) if u.uname == "岚" && u.mid == 42));

    let bgm = parse_multi_search_results(
        MultiSearchType::MediaBangumi,
        &json!({"data": {"result": [{"season_id": 500, "title": "示例番剧", "media_score": {"score": 9.8}}]}}),
    );
    assert!(matches!(&bgm[0], MultiSearchEntry::Bangumi(b) if b.score == "9.8"));

    let live = parse_multi_search_results(
        MultiSearchType::LiveRoom,
        &json!({"data": {"result": [{"roomid": 777, "uid": 5, "uname": "主播", "title": "编码", "online": 3200}]}}),
    );
    assert!(matches!(&live[0], MultiSearchEntry::Live(l) if l.room_id == 777));

    let season = parse_ugc_season(&json!({
        "ugc_season": {
            "id": 91,
            "title": "重构合集",
            "cover": "//i0.hdslb.com/s.jpg",
            "sections": [{
                "episodes": [{ "bvid": "BV1Ep1", "aid": 1, "cid": 2, "title": "第一集", "arc": { "duration": 240 } }]
            }]
        }
    }))
    .unwrap();
    assert_eq!(season.episodes.len(), 1);

    let meta = parse_rich_comment_meta(
        &json!({
            "up_action": { "like": true },
            "content": {
                "pictures": [{ "img_src": "//i0.hdslb.com/c.png" }],
                "emote": { "[点赞]": {} }
            }
        }),
        true,
    );
    assert!(meta.is_pinned && meta.up_liked && meta.pictures.len() == 1 && meta.emote_codes == vec!["[点赞]"]);

    assert_eq!(
        format_bv_share_text("BV1Test", "标题"),
        "标题 https://www.bilibili.com/video/BV1Test"
    );
}
