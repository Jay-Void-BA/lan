//! Offline integration tests for the Slice 6 BiliPai BPX plugin host.
//!
//! These tests do not touch the network: the HTTP bridge uses `OfflineHttpTransport` and the
//! SSRF guard is exercised purely on URL strings, and the sandbox tests use the deterministic
//! pure-Rust interpreter. Every test builds its own isolated temp directory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use lan_plugin_host::*;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_root(tag: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("lan-bpx-{tag}-{}-{serial}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

// ---------------------------------------------------------------------------
// 1. Manifest parsing + validation
// ---------------------------------------------------------------------------

#[test]
fn manifest_v1_v2_parse_and_reject() {
    let v1 = r#"{"id":"community.author.feed","name":"A","version":"1.0.0","bpx_version":1,"slots":["feed.pipe"]}"#;
    let manifest = BpxManifest::from_json(v1).expect("v1 manifest");
    assert_eq!(manifest.bpx_version, 1);
    assert!(manifest.mounts(PluginSlot::FeedPipe));

    let v2 = r#"{"id":"community.author.full","name":"B","version":"2.1.0","bpx_version":2,"slots":["action.menu","comment.composer"],"permissions":["storage","network"],"entry":"main.js"}"#;
    let manifest2 = BpxManifest::from_json(v2).expect("v2 manifest");
    assert_eq!(manifest2.bpx_version, 2);
    assert!(manifest2.has_permission(PluginPermission::Storage));
    assert_eq!(manifest2.slots.len(), 2);

    let bad_id = r#"{"id":"Bad ID!","name":"x","version":"1.0.0","bpx_version":1}"#;
    assert!(matches!(
        BpxManifest::from_json(bad_id),
        Err(PluginError::InvalidManifest(_))
    ));

    let traversal = r#"{"id":"community.author.trav","name":"x","version":"1.0.0","bpx_version":1,"entry":"../../etc/passwd"}"#;
    assert!(matches!(
        BpxManifest::from_json(traversal),
        Err(PluginError::InvalidManifest(_))
    ));

    let unsupported = r#"{"id":"community.author.v3","name":"x","version":"1.0.0","bpx_version":3}"#;
    assert!(matches!(
        BpxManifest::from_json(unsupported),
        Err(PluginError::UnsupportedBpxVersion(3))
    ));

    // All eleven slot ids are represented.
    assert_eq!(PluginSlot::all().len(), 11);
    assert_eq!(PluginSlot::FeedPipe.id(), "feed.pipe");
    assert_eq!(PluginSlot::DetailCompanion.id(), "detail.companion");
}

// ---------------------------------------------------------------------------
// 2. Registry SHA-256 verification + revocation auto-disable
// ---------------------------------------------------------------------------

#[test]
fn registry_sha256_and_revocation() {
    let package = br#"{"id":"community.author.x","name":"x","version":"1.0.0","bpx_version":1}"#;
    let hash = sha256_hex(package);
    assert!(verify_sha256_hex(package, &hash).expect("verify ok"));
    assert!(!verify_sha256_hex(b"tampered", &hash).expect("verify mismatch"));

    let registry_json = format!(
        r#"{{"registryVersion":1,"name":"R","extensions":[{{"id":"community.author.x","name":"x","version":"1.0.0","downloadUrl":"https://example.com/x.bpx.json","sha256":"{hash}"}}]}}"#
    );
    let registry = PluginRegistryIndex::parse(&registry_json).expect("parse registry");
    let entry = registry.find("community.author.x").expect("entry");
    assert!(registry.verify_entry_sha256(entry, package).expect("entry hash"));
    assert_eq!(registry.badge_for(entry), TrustBadge::LocalUnverified);

    let root = temp_root("revoke");
    let mut manager = PluginManager::open(&root).expect("open manager");
    let source = std::str::from_utf8(package).expect("utf8");
    let installed = manager
        .install_bpx_json(source, TrustBadge::CommunitySigned)
        .expect("install");
    assert!(installed.enabled);

    let revoked = RevocationList::parse(&format!(r#"{{"revokedSha256":["{hash}"]}}"#)).expect("revoked");
    assert!(revoked.is_hash_revoked(&hash));
    let disabled = manager.apply_revocations(&revoked).expect("apply");
    assert_eq!(disabled, vec!["community.author.x".to_string()]);

    let listed = manager.list_installed().expect("list");
    assert!(!listed[0].enabled);
    assert_eq!(listed[0].trust, TrustBadge::Revoked);
}

// ---------------------------------------------------------------------------
// 3. BPX v1 rule engine - feed + danmaku filtering
// ---------------------------------------------------------------------------

#[test]
fn bpx_v1_rule_engine_filters_feed_and_danmaku() {
    let pack_json = r#"{
      "bpx_version":1,"id":"community.author.rules","name":"Rules","version":"1.0.0","slots":["feed.pipe"],
      "rules":[
        {"field":"title","op":"contains","value":"广告","action":"hide"},
        {"field":"up_mid","op":"eq","value":12345,"action":"hide"},
        {"field":"duration_sec","op":"ge","value":7200,"action":"fold"},
        {"field":"tags","op":"contains","value":"营销号","action":"hide"},
        {"field":"danmaku_text","op":"contains","value":"剧透","action":"hide"}
      ]
    }"#;
    let pack = BpxRulePack::from_json(pack_json).expect("rule pack");

    let tags = vec!["日常".to_string()];
    let tags_block = vec!["营销号".to_string()];
    let items = vec![
        FeedItemContext { bvid: "BV1", title: "这是一个广告视频", up_name: "UP", up_mid: 1, tags: &tags, duration_sec: 100, view_count: 10_000 },
        FeedItemContext { bvid: "BV2", title: "正常视频", up_name: "UP", up_mid: 12345, tags: &tags, duration_sec: 100, view_count: 10_000 },
        FeedItemContext { bvid: "BV3", title: "超长视频", up_name: "UP", up_mid: 2, tags: &tags, duration_sec: 8_000, view_count: 10_000 },
        FeedItemContext { bvid: "BV4", title: "正常视频", up_name: "UP", up_mid: 3, tags: &tags_block, duration_sec: 100, view_count: 10_000 },
    ];
    let decisions = pack.filter_feed_items(&items);
    assert!(decisions.iter().any(|d| d.index == 0 && d.action == RuleAction::Hide));
    assert!(decisions.iter().any(|d| d.index == 1 && d.action == RuleAction::Hide));
    assert!(decisions.iter().any(|d| d.index == 2 && d.action == RuleAction::Fold));
    assert!(decisions.iter().any(|d| d.index == 3 && d.action == RuleAction::Hide));

    let danmaku = vec![
        DanmakuContext { text: "前方剧透高能", user_mid: 9 },
        DanmakuContext { text: "正常弹幕", user_mid: 8 },
    ];
    let danmaku_decisions = pack.filter_danmaku(&danmaku);
    assert!(danmaku_decisions.iter().any(|d| d.index == 0 && d.action == RuleAction::Hide));
    assert!(!danmaku_decisions.iter().any(|d| d.index == 1));
}

#[test]
fn rule_nested_conditions_and_glob() {
    let json = r#"{"bpx_version":1,"id":"community.author.nested","name":"N","version":"1.0.0","slots":["feed.pipe"],"rules":[
      {"condition":{"and":[{"field":"title","op":"glob","value":"*带货*","case_insensitive":true},{"field":"view_count","op":"lt","value":1000}]},"action":"hide"}
    ]}"#;
    let pack = BpxRulePack::from_json(json).expect("nested pack");
    let empty: Vec<String> = Vec::new();
    let items = vec![
        FeedItemContext { bvid: "BV1", title: "今晚直播带货", up_name: "u", up_mid: 1, tags: &empty, duration_sec: 10, view_count: 50 },
        FeedItemContext { bvid: "BV2", title: "今晚直播带货", up_name: "u", up_mid: 1, tags: &empty, duration_sec: 10, view_count: 5_000 },
    ];
    let decisions = pack.filter_feed_items(&items);
    assert!(decisions.iter().any(|d| d.index == 0 && d.action == RuleAction::Hide));
    assert!(!decisions.iter().any(|d| d.index == 1));
}

// ---------------------------------------------------------------------------
// 4. Composer templates + OLED-safe skin
// ---------------------------------------------------------------------------

#[test]
fn composer_templates_and_oled_skin() {
    let composer_json = r#"{"tabs":[{"title":"快捷","keys":[{"label":"时间","insert":"现在是{{time}}，UP是{{up_name}}"},{"label":"地点","insert":"{{date}} 在此","variants":["改天"]}]}]}"#;
    let spec = ComposerSpec::from_json(composer_json).expect("composer");
    let ctx = ComposerContext {
        time: "20:15".to_string(),
        date: "2026-12-27".to_string(),
        selection: "选中".to_string(),
        up_name: Some("某UP".to_string()),
        bvid: Some("BV1".to_string()),
    };
    let inserts = spec.quick_inserts(&ctx);
    assert!(inserts
        .iter()
        .any(|(label, text)| label == "时间" && text.contains("20:15") && text.contains("某UP")));
    let expanded = spec.expand_key("地点", &ctx).expect("expand");
    assert_eq!(expanded[0], "2026-12-27 在此");

    // A plugin requesting a white/grey background must never overwrite the pure-black canvas.
    let skin_json = r##"{"skin":{"surfaces":["home"],"tokens":{"light":{"background":"#FFFFFF"},"dark":{"background":"#FFFFFF","accent":"#222222","seekbarAccent":"#333333","textPrimary":"#FFFFFF"}}}}"##;
    let skin = SkinSpec::from_json(skin_json).expect("skin");
    let resolved = resolve_skin(&skin);
    assert_eq!(resolved.canvas, "#000000");
    assert!(resolved.background_ignored);
    assert!(resolved.meets_wcag_aa());
    assert!(resolved.accent_contrast() >= 4.5);
}

// ---------------------------------------------------------------------------
// 5. SSRF guard
// ---------------------------------------------------------------------------

#[test]
fn network_policy_blocks_ssrf_and_allows_public() {
    let policy = NetworkPolicy::new();
    let blocked = [
        "http://127.0.0.1/",
        "http://10.0.0.5/",
        "http://192.168.1.10/",
        "http://169.254.169.254/latest/meta-data",
        "http://[::1]/",
        "file:///etc/passwd",
        "http://localhost/",
        "http://172.16.5.5/",
    ];
    for url in blocked {
        assert!(policy.validate_url(url).is_err(), "should block {url}");
    }
    assert!(policy
        .validate_url("https://api.bilibili.com/x/web-interface/nav")
        .is_ok());

    let allow = NetworkPolicy::with_allowlist(vec!["api.bilibili.com".to_string()]);
    assert!(allow.validate_url("https://api.bilibili.com/x").is_ok());
    assert!(allow.validate_url("https://evil.example.com/x").is_err());
}

// ---------------------------------------------------------------------------
// 6. Per-account storage isolation + quota
// ---------------------------------------------------------------------------

#[test]
fn per_account_storage_isolation_and_quota() {
    let root = temp_root("storage");
    let mut alice = PluginStorage::open(&root, "community.author.store", 1001).expect("alice");
    let mut bob = PluginStorage::open(&root, "community.author.store", 2002).expect("bob");
    let mut guest = PluginStorage::open(&root, "community.author.store", 0).expect("guest");

    alice.set("token", "alice-value").expect("set alice");
    bob.set("token", "bob-value").expect("set bob");
    guest.set("token", "guest-value").expect("set guest");

    assert_eq!(alice.get("token"), Some("alice-value"));
    assert_eq!(bob.get("token"), Some("bob-value"));
    assert_eq!(guest.get("token"), Some("guest-value"));

    // Reload from disk and confirm isolation persisted.
    let alice_reloaded = PluginStorage::open(&root, "community.author.store", 1001).expect("reload");
    assert_eq!(alice_reloaded.get("token"), Some("alice-value"));
    assert_eq!(bob.get("token"), Some("bob-value"));

    // Quota enforcement (256 KiB) reverts the offending write.
    let mut quota = PluginStorage::open(&root, "community.author.quota", 1001).expect("quota");
    let big = "x".repeat(300 * 1024);
    let error = quota.set("big", &big).expect_err("quota exceeded");
    assert!(matches!(error, PluginError::StorageError(_)));
    assert!(quota.get("big").is_none());
}

// ---------------------------------------------------------------------------
// 7. PluginManager lifecycle
// ---------------------------------------------------------------------------

#[test]
fn manager_install_persist_toggle_setting_inspect_uninstall() {
    let root = temp_root("manager");
    let json = r#"{"bpx_version":1,"id":"community.author.life","name":"Life","version":"1.0.0","slots":["feed.pipe"],"settings":[{"type":"toggle","key":"enabled","label":"启用","default":true}]}"#;

    {
        let mut manager = PluginManager::open(&root).expect("open");
        let installed = manager
            .install_bpx_json(json, TrustBadge::CommunitySigned)
            .expect("install");
        assert_eq!(installed.manifest.id, "community.author.life");
        assert!(installed.enabled);
        assert_eq!(
            installed.setting("enabled"),
            Some(&serde_json::Value::Bool(true))
        );
    }
    {
        let mut manager = PluginManager::open(&root).expect("reopen");
        let list = manager.list_installed().expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].manifest.id, "community.author.life");

        manager.set_enabled("community.author.life", false).expect("disable");
        manager
            .update_plugin_setting(
                "community.author.life",
                "enabled",
                serde_json::Value::Bool(false),
            )
            .expect("update setting");

        let source = manager.inspect_source("community.author.life").expect("source");
        assert!(source.contains("community.author.life"));

        let relisted = manager.list_installed().expect("relist");
        assert!(!relisted[0].enabled);
        assert_eq!(
            relisted[0].setting("enabled"),
            Some(&serde_json::Value::Bool(false))
        );

        manager.uninstall("community.author.life").expect("uninstall");
        assert!(manager.list_installed().expect("empty").is_empty());
        assert!(manager.inspect_source("community.author.life").is_err());
    }
}

// ---------------------------------------------------------------------------
// 8. BPX v2 .bpx.js bridge, permission denial, budget containment
// ---------------------------------------------------------------------------

#[test]
fn bpx_v2_js_bridge_permission_and_budget() {
    let source = r#"
globalThis.BPX = {
  manifest: {
    "bpx_version": 2,
    "id": "community.author.bridge",
    "name": "Bridge",
    "version": "1.0.0",
    "slots": ["action.menu"],
    "permissions": ["storage"]
  },
  handlers: {
    onAction(ctx) {
      const digest = BiliPai.crypto.sha256("abc");
      BiliPai.storage.set("digest", digest);
      return BiliPai.storage.get("digest");
    },
    onNet(ctx) {
      return BiliPai.http.get("https://api.bilibili.com/x/web-interface/nav");
    },
    onLoop(ctx) {
      while (true) {
      }
      return "never";
    }
  }
};
"#;
    let root = temp_root("bridge");
    let runtime = BpxJsRuntime::from_source(source, SandboxBudget::default()).expect("runtime");
    assert_eq!(runtime.manifest().id, "community.author.bridge");
    let storage = PluginStorage::open(&root, "community.author.bridge", 0).expect("storage");
    let mut bridge = HostBridge::new(runtime.manifest().clone(), storage);

    let out = runtime
        .call_handler("onAction", &mut bridge, &serde_json::json!({}))
        .expect("onAction");
    assert_eq!(out, serde_json::Value::String(sha256_hex(b"abc")));

    let permission_error = runtime
        .call_handler("onNet", &mut bridge, &serde_json::json!({}))
        .expect_err("network denied");
    assert!(matches!(permission_error, PluginError::PermissionDenied(_)));

    let budget_error = runtime
        .call_handler("onLoop", &mut bridge, &serde_json::json!({}))
        .expect_err("budget");
    assert!(matches!(budget_error, PluginError::BudgetExceeded(_)));

    // Direct bridge crypto / html calls.
    assert_eq!(
        bridge.html_extract_text("<div class='x'>你好 <b>世界</b></div>", ".x"),
        "你好 世界"
    );
    assert_eq!(
        bridge
            .html_select_attr("<a href='https://b.example/x'>go</a>", "a", "href")
            .as_deref(),
        Some("https://b.example/x")
    );
    assert_eq!(bridge.crypto_base64_encode(b"hi"), "aGk=");
    assert_eq!(bridge.crypto_md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
}

// ---------------------------------------------------------------------------
// 9. Built-in sample catalog
// ---------------------------------------------------------------------------

#[test]
fn builtin_samples_are_valid_and_installable() {
    let samples = builtin_sample_plugins();
    assert_eq!(samples.len(), 4);
    for sample in &samples {
        let manifest = BpxManifest::from_json(&sample.raw_json).expect("sample manifest");
        assert_eq!(manifest.id, sample.id);
    }

    let root = temp_root("samples");
    let mut manager = PluginManager::open(&root).expect("open");
    let installed = manager.install_builtin_samples().expect("install samples");
    assert_eq!(installed.len(), 4);
    assert_eq!(manager.list_installed().expect("list").len(), 4);
}

// ---------------------------------------------------------------------------
// 10. Trust: key pinning + HMAC signatures + SHA-256 integrity
// ---------------------------------------------------------------------------

#[test]
fn trust_keypinning_and_hmac_signature() {
    let mut pins = KeyPinStore::new();
    let pem = "-----BEGIN PUBLIC KEY-----\nABC\n-----END PUBLIC KEY-----";
    pins.check_and_pin("official", pem).expect("first pin");
    assert_eq!(pins.len(), 1);
    pins.check_and_pin("official", pem).expect("same pin");
    assert!(matches!(
        pins.check_and_pin("official", "different-key"),
        Err(PluginError::SignatureInvalid(_))
    ));

    let key = PinnedKey {
        key_id: "official".to_string(),
        key_material: "secret-key".to_string(),
    };
    let payload = b"package-bytes";
    let signature = hmac_sha256_base64(b"secret-key", payload).expect("sign");
    let verifier = HmacSha256Verifier;
    assert!(verifier.verify(payload, &signature, &key).expect("verify"));
    assert!(!verifier.verify(b"tampered", &signature, &key).expect("verify tampered"));

    assert!(verify_sha256_hex(b"x", "zz").is_err());
}

// ---------------------------------------------------------------------------
// 11. Slot dispatch isolation
// ---------------------------------------------------------------------------

#[test]
fn slot_dispatch_is_isolated() {
    let source = r#"
globalThis.BPX = {
  manifest: { "bpx_version":2, "id":"community.author.disp", "name":"D", "version":"1.0.0", "slots":["action.menu","channel.feed"] },
  handlers: {
    onAction(ctx) { return { "ok": true }; },
    loadChannelFeed(ctx) { while (true) {} }
  }
};
"#;
    let root = temp_root("dispatch");
    let runtime = BpxJsRuntime::from_source(source, SandboxBudget::default()).expect("runtime");
    let storage = PluginStorage::open(&root, "community.author.disp", 0).expect("storage");
    let mut bridge = HostBridge::new(runtime.manifest().clone(), storage);

    let action = SlotDispatcher::dispatch(
        &runtime,
        PluginSlot::ActionMenu,
        &mut bridge,
        &serde_json::json!({}),
    );
    assert!(action.is_handled());

    let feed = SlotDispatcher::dispatch(
        &runtime,
        PluginSlot::ChannelFeed,
        &mut bridge,
        &serde_json::json!({}),
    );
    assert!(matches!(
        feed,
        SlotOutcome::Failed(PluginError::BudgetExceeded(_))
    ));

    let skipped = SlotDispatcher::dispatch(
        &runtime,
        PluginSlot::PlayerControl,
        &mut bridge,
        &serde_json::json!({}),
    );
    assert!(matches!(skipped, SlotOutcome::Skipped));
}

// ---------------------------------------------------------------------------
// 12. HTTP call budget accounting (per invocation)
// ---------------------------------------------------------------------------

#[test]
fn http_call_budget_is_enforced() {
    use std::sync::Mutex;

    struct CountingTransport {
        calls: Mutex<u32>,
    }
    impl HttpTransport for CountingTransport {
        fn get(
            &self,
            _url: &str,
            _headers: &[(String, String)],
        ) -> Result<HttpResponse, PluginError> {
            let mut calls = self.calls.lock().expect("lock");
            *calls += 1;
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: b"ok".to_vec(),
            })
        }
        fn post(
            &self,
            _url: &str,
            _headers: &[(String, String)],
            _body: &[u8],
        ) -> Result<HttpResponse, PluginError> {
            self.get(_url, _headers)
        }
    }

    let manifest = BpxManifest::from_json(
        r#"{"id":"community.author.http","name":"H","version":"1.0.0","bpx_version":2,"slots":["channel.feed"],"permissions":["network"]}"#,
    )
    .expect("manifest");
    let root = temp_root("http");
    let storage = PluginStorage::open(&root, "community.author.http", 0).expect("storage");
    let budget = SandboxBudget {
        max_http_calls_per_invocation: 2,
        ..SandboxBudget::default()
    };
    let mut bridge = HostBridge::new(manifest, storage).with_budget(budget);
    bridge.set_transport(Box::new(CountingTransport {
        calls: Mutex::new(0),
    }));

    bridge.begin_invocation();
    assert!(bridge.http_get("https://api.bilibili.com/x").is_ok());
    assert!(bridge.http_get("https://api.bilibili.com/y").is_ok());
    assert!(matches!(
        bridge.http_get("https://api.bilibili.com/z"),
        Err(PluginError::BudgetExceeded(_))
    ));
}
