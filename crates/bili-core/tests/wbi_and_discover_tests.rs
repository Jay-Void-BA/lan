use std::collections::BTreeMap;
use std::io::Cursor;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bili_core::api::discover::{
    format_count_cn, format_duration, generate_downsampled_blur_rgba, normalize_cover_url,
    rgba_to_bgra_u32, DiscoverChannel, DiscoverClient,
};
use bili_core::auth::wbi::{
    extract_key_stem, gen_web_ticket_hexsign, mixin_key, wbi_sign, WbiKeyManager, WbiKeys,
    WbiSignOptions, MIXIN_KEY_ENC_TAB,
};
use bili_core::config::AppBrandConfig;
use bili_core::http::headers::{
    build_guest_reqwest_client, generate_buvid3, is_bilibili_domain,
};
use hmac::{Hmac, Mac};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use md5::{Digest, Md5};
use serde_json::json;
use sha2::Sha256;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn make_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(width, height, Rgba(color));
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode test PNG");
    cursor.into_inner()
}

#[test]
fn wbi_mixin_and_sign_filters_special_chars_and_uses_percent20() {
    let img_url = "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png";
    let sub_url = "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png?from=nav";
    let img_key = extract_key_stem(img_url).expect("img stem");
    let sub_key = extract_key_stem(sub_url).expect("sub stem");
    assert_eq!(img_key, "7cd084941338484aae1ad9425b84077c");
    assert_eq!(sub_key, "4932caff0ff746eab6f01bf08b70ac45");
    assert_eq!(extract_key_stem("https://i0.hdslb.com/bfs/wbi/"), None);

    let combined: Vec<char> = img_key.chars().chain(sub_key.chars()).collect();
    let expected_mixin: String = MIXIN_KEY_ENC_TAB
        .iter()
        .take(32)
        .map(|&idx| combined[idx])
        .collect();
    let actual_mixin = mixin_key(&img_key, &sub_key);
    assert_eq!(actual_mixin.len(), 32);
    assert_eq!(actual_mixin, expected_mixin);

    let mut mac =
        Hmac::<Sha256>::new_from_slice(b"XgwsnGZ1p").expect("HMAC accepts keys of any length");
    mac.update(b"ts1700000000");
    let expected_hexsign = hex::encode(mac.finalize().into_bytes());
    let actual_hexsign = gen_web_ticket_hexsign(1_700_000_000);
    assert_eq!(actual_hexsign.len(), 64);
    assert_eq!(actual_hexsign, expected_hexsign);

    let keys = WbiKeys {
        img_key,
        sub_key,
        expires_at_ms: u64::MAX,
    };
    let mut params = BTreeMap::new();
    params.insert("foo".to_string(), "hello world!'()*".to_string());
    params.insert("a".to_string(), "1~2-3_4.5".to_string());

    let signed = wbi_sign(
        params.clone(),
        &keys,
        1_700_000_000,
        WbiSignOptions::default(),
    );
    assert_eq!(
        signed.get("foo").map(String::as_str),
        Some("hello world")
    );
    assert_eq!(
        signed.get("wts").map(String::as_str),
        Some("1700000000")
    );
    assert!(!signed.contains_key("dm_img_list"));
    assert!(!signed.contains_key("dm_img_str"));
    assert!(!signed.contains_key("dm_cover_img_str"));
    assert!(!signed.contains_key("dm_img_inter"));

    let expected_query = format!("a=1~2-3_4.5&foo=hello%20world&wts=1700000000{actual_mixin}");
    let expected_w_rid = hex::encode(Md5::digest(expected_query.as_bytes()));
    assert_eq!(
        signed.get("w_rid").map(String::as_str),
        Some(expected_w_rid.as_str())
    );

    let signed_with_dm = wbi_sign(
        params,
        &keys,
        1_700_000_000,
        WbiSignOptions {
            include_dm_img: true,
        },
    );
    assert!(signed_with_dm.contains_key("dm_img_list"));
    assert!(signed_with_dm.contains_key("dm_img_str"));
    assert!(signed_with_dm.contains_key("dm_cover_img_str"));
    assert!(signed_with_dm.contains_key("dm_img_inter"));
    assert_ne!(signed_with_dm.get("w_rid"), signed.get("w_rid"));
}

#[tokio::test]
async fn wbi_manager_prefers_gen_web_ticket_and_deduplicates_concurrent_refresh() {
    let server = MockServer::start().await;
    let now = current_unix_secs();

    Mock::given(method("POST"))
        .and(path("/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket"))
        .and(query_param("key_id", "ec02"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(50))
                .set_body_json(json!({
                    "code": 0,
                    "message": "",
                    "data": {
                        "ticket": "test-ticket",
                        "created_at": now,
                        "ttl": 259200,
                        "nav": {
                            "img": "https://i0.hdslb.com/bfs/wbi/ticket_img_key.png",
                            "sub": "https://i0.hdslb.com/bfs/wbi/ticket_sub_key.png"
                        }
                    }
                })),
        )
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;

    let client = build_guest_reqwest_client().expect("guest client");
    let manager = WbiKeyManager::new(server.uri(), client);

    let (first, second) = tokio::join!(
        manager.get_keys(Some("csrf-token"), false),
        manager.get_keys(Some("csrf-token"), false)
    );
    let first = first.expect("first fetch");
    let second = second.expect("second fetch");
    assert_eq!(first.img_key, "ticket_img_key");
    assert_eq!(first.sub_key, "ticket_sub_key");
    assert_eq!(first, second);

    let cached = manager.get_keys(None, false).await.expect("cached fetch");
    assert_eq!(cached, first);
}

#[tokio::test]
async fn wbi_manager_falls_back_to_nav_on_ticket_failure() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket"))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/nav"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -101,
            "message": "账号未登录",
            "data": {
                "wbi_img": {
                    "img_url": "https://i0.hdslb.com/bfs/wbi/nav_img_stem.png",
                    "sub_url": "https://i0.hdslb.com/bfs/wbi/nav_sub_stem.png"
                }
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = build_guest_reqwest_client().expect("guest client");
    let manager = WbiKeyManager::new(server.uri(), client);
    let keys = manager.get_keys(None, false).await.expect("fallback keys");
    assert_eq!(keys.img_key, "nav_img_stem");
    assert_eq!(keys.sub_key, "nav_sub_stem");

    let min_expected_ms = current_unix_secs()
        .saturating_add(23 * 3600)
        .saturating_mul(1000);
    assert!(keys.expires_at_ms > min_expected_ms);
}

#[tokio::test]
async fn discover_client_parses_popular_recommend_partition_and_live() {
    let api_server = MockServer::start().await;
    let live_server = MockServer::start().await;
    let now = current_unix_secs();

    Mock::given(method("POST"))
        .and(path("/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "",
            "data": {
                "created_at": now,
                "ttl": 259200,
                "nav": {
                    "img": "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png",
                    "sub": "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png"
                }
            }
        })))
        .mount(&api_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/wbi/index/top/feed/rcmd"))
        .and(query_param("fresh_type", "3"))
        .and(query_param("ps", "16"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "item": [
                    {
                        "id": 1001,
                        "bvid": "BV1REC000001",
                        "cid": 2001,
                        "title": "推荐视频测试",
                        "pic": "http://i0.hdslb.com/bfs/archive/rec.jpg",
                        "duration": 185,
                        "pubdate": 1700000001,
                        "owner": { "name": "岚测试UP", "mid": 42 },
                        "stat": { "view": 12345, "danmaku": 67 },
                        "rcmd_reason": { "content": "编辑精选" }
                    },
                    {
                        "goto": "ad",
                        "title": "Should be skipped"
                    }
                ]
            }
        })))
        .mount(&api_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/x/web-interface/popular"))
        .and(query_param("pn", "1"))
        .and(query_param("ps", "16"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": [
                    {
                        "aid": 1002,
                        "bvid": "BV1POP000002",
                        "cid": 2002,
                        "title": "热门视频测试",
                        "pic": "https://i1.hdslb.com/bfs/archive/pop.jpg@672w_378h_1c.webp",
                        "duration": 90,
                        "pubdate": 1700000002,
                        "owner": { "name": "热门作者", "mid": 99 },
                        "stat": { "view": 250000, "danmaku": 321 },
                        "rcmd_reason": { "content": "很多人点赞" }
                    }
                ]
            }
        })))
        .mount(&api_server)
        .await;

    // Simulate blocked ranking/v2 so Partition falls back cleanly to Popular.
    Mock::given(method("GET"))
        .and(path("/x/web-interface/ranking/v2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -352,
            "message": "risk control"
        })))
        .mount(&api_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/room/v3/area/getRoomList"))
        .and(query_param("platform", "web"))
        .and(query_param("parent_area_id", "0"))
        .and(query_param("area_id", "0"))
        .and(query_param("sort_type", "online"))
        .and(query_param("page", "1"))
        .and(query_param("page_size", "16"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "list": [
                    {
                        "roomid": 88888,
                        "title": "直播间测试",
                        "uname": "主播岚",
                        "uid": 777,
                        "user_cover": "//i2.hdslb.com/bfs/live/room.jpg",
                        "online": 45678,
                        "area_name": "科技"
                    }
                ]
            }
        })))
        .mount(&live_server)
        .await;

    let portrait_png = make_png(200, 400, [255, 255, 255, 255]);
    Mock::given(method("GET"))
        .and(path("/portrait.png"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(portrait_png, "image/png"))
        .mount(&api_server)
        .await;

    let landscape_png = make_png(400, 200, [10, 20, 30, 255]);
    Mock::given(method("GET"))
        .and(path("/landscape.png"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(landscape_png, "image/png"))
        .mount(&api_server)
        .await;

    let client = DiscoverClient::new_with_bases(api_server.uri(), live_server.uri())
        .expect("discover client");

    let rec = client
        .fetch_channel(DiscoverChannel::Recommend, 1)
        .await
        .expect("recommend feed");
    assert_eq!(rec.len(), 1);
    assert_eq!(rec[0].bvid, "BV1REC000001");
    assert_eq!(rec[0].aid, 1001);
    assert_eq!(rec[0].cid, 2001);
    assert_eq!(
        rec[0].cover_url,
        "https://i0.hdslb.com/bfs/archive/rec.jpg@480w_300h_1c.jpg"
    );
    assert_eq!(rec[0].duration_secs, 185);
    assert_eq!(rec[0].view_count, 12345);
    assert_eq!(rec[0].danmaku_count, 67);
    assert_eq!(rec[0].badge, "编辑精选");
    assert!(!rec[0].is_live);

    let pop = client
        .fetch_channel(DiscoverChannel::Popular, 1)
        .await
        .expect("popular feed");
    assert_eq!(pop.len(), 1);
    assert_eq!(pop[0].bvid, "BV1POP000002");
    assert_eq!(
        pop[0].cover_url,
        "https://i1.hdslb.com/bfs/archive/pop.jpg@672w_378h_1c.webp"
    );

    let part = client
        .fetch_channel(DiscoverChannel::Partition, 1)
        .await
        .expect("partition fallback feed");
    assert_eq!(part.len(), 1);
    assert_eq!(part[0].bvid, "BV1POP000002");

    let live = client
        .fetch_channel(DiscoverChannel::Live, 1)
        .await
        .expect("live feed");
    assert_eq!(live.len(), 1);
    assert!(live[0].is_live);
    assert_eq!(live[0].room_id, 88888);
    assert_eq!(live[0].online_count, 45678);
    assert_eq!(live[0].badge, "科技");
    assert_eq!(
        live[0].cover_url,
        "https://i2.hdslb.com/bfs/live/room.jpg@480w_300h_1c.jpg"
    );

    let live_fallback_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/room/v3/area/getRoomList"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": -352,
            "message": "risk control"
        })))
        .expect(1)
        .mount(&live_fallback_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/xlive/web-interface/v1/webMain/getList"))
        .and(query_param("platform", "web"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "data": {
                "recommend_room_list": [
                    {
                        "roomid": 99999,
                        "title": "兜底直播间",
                        "uname": "兜底主播",
                        "uid": 888,
                        "cover": "http://i2.hdslb.com/bfs/live/fallback.jpg",
                        "online": 12000,
                        "area_name": "娱乐"
                    }
                ]
            }
        })))
        .expect(1)
        .mount(&live_fallback_server)
        .await;

    let fallback_client =
        DiscoverClient::new_with_bases(api_server.uri(), live_fallback_server.uri())
            .expect("fallback discover client");
    let live_fallback = fallback_client
        .fetch_channel(DiscoverChannel::Live, 1)
        .await
        .expect("live fallback feed");
    assert_eq!(live_fallback.len(), 1);
    assert!(live_fallback[0].is_live);
    assert_eq!(live_fallback[0].room_id, 99999);
    assert_eq!(live_fallback[0].online_count, 12000);
    assert_eq!(live_fallback[0].badge, "娱乐");
    assert_eq!(
        live_fallback[0].cover_url,
        "https://i2.hdslb.com/bfs/live/fallback.jpg@480w_300h_1c.jpg"
    );

    let portrait_cover = client
        .fetch_cover(&format!("{}/portrait.png", api_server.uri()))
        .await
        .expect("portrait cover");
    assert!(portrait_cover.is_portrait);
    assert_eq!(portrait_cover.width, 200);
    assert_eq!(portrait_cover.height, 400);
    assert_eq!(portrait_cover.blur_width, 25);
    assert_eq!(portrait_cover.blur_height, 50);
    assert_eq!(portrait_cover.blur_rgba.len(), 25 * 50 * 4);

    let landscape_cover = client
        .fetch_cover(&format!("{}/landscape.png", api_server.uri()))
        .await
        .expect("landscape cover");
    assert!(!landscape_cover.is_portrait);
    assert!(landscape_cover.blur_rgba.is_empty());
}

#[test]
fn cover_downsampled_blur_and_bgra_conversion_and_formatters() {
    let white = vec![255u8; 320 * 640 * 4];
    let (bw, bh, blur) = generate_downsampled_blur_rgba(&white, 320, 640);
    assert_eq!((bw, bh), (40, 80));
    assert_eq!(blur.len(), 40 * 80 * 4);
    assert_eq!(blur[0], 140);
    assert_eq!(blur[1], 140);
    assert_eq!(blur[2], 140);
    assert_eq!(blur[3], 255);

    let small = vec![128u8; 64 * 64 * 4];
    let (sbw, sbh, _) = generate_downsampled_blur_rgba(&small, 64, 64);
    assert_eq!((sbw, sbh), (16, 16));

    let large = vec![128u8; 1600 * 1600 * 4];
    let (lbw, lbh, _) = generate_downsampled_blur_rgba(&large, 1600, 1600);
    assert_eq!((lbw, lbh), (96, 96));

    assert_eq!(rgba_to_bgra_u32(&[0x11, 0x22, 0x33, 0x44]), vec![0x4411_2233]);

    assert_eq!(format_count_cn(0), "0");
    assert_eq!(format_count_cn(9999), "9999");
    assert_eq!(format_count_cn(10_000), "1.0万");
    assert_eq!(format_count_cn(123_456), "12.3万");
    assert_eq!(format_count_cn(100_000_000), "1.0亿");
    assert_eq!(format_count_cn(250_000_000), "2.5亿");

    assert_eq!(format_duration(0), "00:00");
    assert_eq!(format_duration(59), "00:59");
    assert_eq!(format_duration(65), "01:05");
    assert_eq!(format_duration(3661), "1:01:01");

    assert_eq!(
        normalize_cover_url("http://i0.hdslb.com/bfs/archive/a.jpg"),
        "https://i0.hdslb.com/bfs/archive/a.jpg@480w_300h_1c.jpg"
    );
    assert_eq!(
        normalize_cover_url("//i1.hdslb.com/bfs/archive/b.png"),
        "https://i1.hdslb.com/bfs/archive/b.png@480w_300h_1c.jpg"
    );
    assert_eq!(
        normalize_cover_url("https://i0.hdslb.com/bfs/archive/c.jpg@100w.webp"),
        "https://i0.hdslb.com/bfs/archive/c.jpg@100w.webp"
    );
    assert_eq!(
        normalize_cover_url("https://i0.hdslb.com/bfs/archive/d.jpg?k=v"),
        "https://i0.hdslb.com/bfs/archive/d.jpg?k=v"
    );
    assert_eq!(
        normalize_cover_url("https://example.com/e.jpg"),
        "https://example.com/e.jpg"
    );
    assert_eq!(
        normalize_cover_url("https://evilhdslb.com/f.jpg"),
        "https://evilhdslb.com/f.jpg"
    );

    assert!(is_bilibili_domain("bilibili.com"));
    assert!(is_bilibili_domain("API.LIVE.BILIBILI.COM"));
    assert!(is_bilibili_domain("i0.hdslb.com"));
    assert!(is_bilibili_domain("upos.bilivideo.cn"));
    assert!(!is_bilibili_domain("evilbilibili.com"));
    assert!(!is_bilibili_domain(".bilibili.com"));
    assert!(!is_bilibili_domain("example.com"));

    let buvid3 = generate_buvid3();
    assert!(buvid3.ends_with("infoc"));
    assert_eq!(buvid3.len(), 41);

    for (idx, channel) in DiscoverChannel::ALL.iter().enumerate() {
        assert_eq!(channel.index(), idx);
        assert_eq!(DiscoverChannel::from_index(idx), *channel);
    }
    assert_eq!(DiscoverChannel::Recommend.label(), "推荐");
    assert_eq!(DiscoverChannel::Popular.label(), "热门");
    assert_eq!(DiscoverChannel::Partition.label(), "分区");
    assert_eq!(DiscoverChannel::Live.label(), "直播");
    assert_eq!(DiscoverChannel::from_index(99), DiscoverChannel::Recommend);

    let brand = AppBrandConfig::current();
    assert_eq!(brand.display_name, "岚");
    assert_eq!(brand.package_id, "io.github.lan.mobile");
    assert_eq!(brand.license, "GNU GPL v3.0");
}
