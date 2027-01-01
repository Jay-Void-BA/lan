# Lan Mobile Client — Locked UI v2 Design & Vertical-Slice Plan

> **Status**: UI v3 Revised & Locked on 2026-12-26, amended 2026-12-27 with locked user rulings (Settings entry strictly in `我的`; full-screen safe-area flush bottom docks; Option B Live Mini-Video Bar; ceremonial 3D Turnstile cold launch; decluttered Settings + always-visible `开发者`; six-method BiliPai login parity) and the Slice 6 BPX plugin research (Web UI Demo review gate BEFORE porting to Makepad 2.0; ask user before starting every future slice)
> **Development Branch**: `feat/lan-v1` (local code editing only, zero local compilation; `git push` -> Colab `T4 HIGHMEM` persistent build/test/UI preview + existing CNB-first dual-track CI)
> **Branding / Release Metadata**: Deferred until pre-release; keep display name (`岚` / `Lan`), bundle ID (`io.github.lan.mobile`), and repo URL (`LAN_REPO_URL`) in a single centralized config module.
> **Supersedes**: Visual/UI sections (Section 8) of [`2026-12-07-lan-mobile-client-design.md`](./2026-12-07-lan-mobile-client-design.md); retains core Rust + Zig + Makepad 2.0 (`15cf31c3a0f67f762acf7c382b8322554b6415d3`) + zero-Gradle Loopback proxy architecture.

---

## 1. Locked Design Decisions (UI v3 — Metro Dominant + Apple/M3 Micro-Chamfer)

### 1.1 Visual Language, Font & Color System (OLED Pure Black ONLY)
- **Dark Mode ONLY (`#000000` OLED Pure Black)**: No light mode; every surface, scrim, hairline, and typographic contrast tier is tuned exclusively for `#000000`.
- **Mandatory Typeface**: **Source Han Sans (思源黑体)** exclusively across the entire app (zero Songti/serif fallback):
  - Main Pivot & sub-page hero titles: **ExtraLight / Light (`200–300`)**, giant `34–42px`, tight tracking (`-0.025em`) for unmistakable Windows Phone knife-edge lightness.
  - Video titles & metadata: **Regular / Medium (`400–500`)** for crisp legibility and sharp typographic contrast.
- **Accent Color**: **Classic WP Razor Ice Cyan (`#1BA1E2`)** on pure `#000000` (used strictly for active indicators, WP rectangular toggle switches, active progress bars, and search focus hairlines; minimal crimson `#E53935` only for live indicator dot/errors).
- **Geometry (Metro UI Dominant + Apple/M3 Micro-Chamfers)**:
  - **Zero drop shadows, zero rounded gray card boxes** on Settings / Profile / feeds (pure frameless WP typography printed straight onto `#000000`).
  - Refined micro-chamfers where media/discrete controls meet canvas: `4px` video cover chamfer (`0px` full-bleed sticky player), `2px` WP rectangular toggle switches, `10–12px` top chamfer on modal overlays/sheets.
- **Cover Metadata & 9:16 Portrait Fill (11A)**:
  - Frameless dual-column Discover thumbnails use **borderless crisp white metadata text over a thin bottom gradient scrim** (zero heavy black pill capsules over video covers!).
  - 9:16 portrait covers in 16:9 / 16:10 slots use background-thread `1/8`–`1/16` downsampled pre-blurred texture + dark scrim.

### 1.2 Information Architecture, Top Pivot & Anti-Mistouch Guards
- **Top-Level Navigation — Full-Screen Top Metro Pivot (NO Bottom Tab Bar!)**:
  - Top giant `38px` Source Han Sans ExtraLight/Light Pivot: **`发现` / `动态` / `片库` / `我的`** (active `#FFFFFF` Light, inactive `rgba(255,255,255,0.28)` ExtraLight, right-edge peek without ellipsis).
  - **Negative-1 Full-Screen Vertical Story (Swipe-Driven, NOT Tap!)**: Swiping right from `发现` seamlessly drags in full-screen vertical Story playback (`[负一屏: 竖屏播放] ← [发现] → [动态] → [片库] → [我的]`). Inside Story, vertical swipe switches videos; swiping left (or system Back) glides smoothly back to `发现`. When playing a landscape video inside vertical Story, use pure OLED `#000000` background (NO stretched/blurred backdrop).
  - **Full-Screen Horizontal Swipe Anywhere**: Switches `[竖屏播放] ↔ [发现] ↔ [动态] ↔ [片库] ↔ [我的]` (strict angle lock `|Δx| > 1.5|Δy|`, `20dp` edge exclusion for OS back gesture, `0.42×` header parallax, non-looping damped bounce at far edges).
- **Discover Sub-Channels (Tap-Only Strip, Directional Animated Slide)**:
  - Directly below Main Pivot on `发现` only: ultra-clean `13px` borderless text row `推荐  热门  分区  直播` (tap-only, active `#FFFFFF` + `2px` `#1BA1E2` underline; switching sub-channels animates with directional snappy staggered horizontal slide `180ms`, interruptible).
- **Universal Animated Transitions & WP Cold Launch**:
  - **Zero hard cuts anywhere**: EVERY page, sub-channel, segment, sheet, overlay, and player transition is animated and interruptible.
  - **Slow, Ceremonial 3D Turnstile Cold Launch**: On cold app launch, all first-screen components sweep in right-to-left with an authentic left-hinge `rotateY` 3D Turnstile wave, staged as a deliberate ceremony rather than a snappy micro-transition: **~650–750ms per item**, **~75–80ms stagger**, **~1.1–1.2s total**. The wave travels across the Giant Pivot header → sub-tabs → initial feed cards → bottom search dock. Still immediately interruptible on touch.
  - **3D Turnstile Sub-Pages**: Both **Video Player** AND **Settings** enter/exit via snappy, interruptible 3D perspective `rotateY` Turnstile (`~190ms` in / `~150ms` out, C0-continuous non-ghosting cross-dip).
- **Decluttered Everyday Settings + Always-Visible `开发者` Section (UI Remains Pure WP Frameless)**:
  - Settings UI stays 100% pure frameless WP typography + rectangular switches on `#000000`; the entry lives strictly inside `我的` → `设置`.
  - Everyday top-level categories are exactly: **`外观与动效` / `播放习惯` / `弹幕显示` / `下载与缓存` / `账号与隐私` / `插件中心` / `帮助与关于` / `开发者`** (eight entries, with `开发者` always visible at the bottom).
  - **Everyday categories hold zero geek knobs.** ALL engineering/geek switches live inside the always-visible bottom **`开发者`** section: `OS 原生硬解桥接`, `AV1/HEVC/AVC 编码优先级`, `音画同步毫秒偏移`, `蓝牙 3s 软挂起参数`, `zig-core 诊断`, `多账号用途路由与 SHA-256 诊断`.
- **Bottom Borderless Line-Only Search Bar (`发现` Only + Anti-Mistouch, NO Settings Gear)**:
  - Pure **borderless, line-only** bottom search bar (NO pill, NO gray box — just a crisp `1px` bottom hairline snapping to `1.5px #1BA1E2` on focus, minimal search icon + prompt). **No Settings gear beside the dock**; Settings is entered strictly from the `我的` → `设置` row (see below).
  - Appears ONLY on `发现` (fades out on `动态/片库/我的`); ignores drag/scroll movements (`> 8px`) to prevent mistouch; **auto-tucks down on upward feed scroll** and glides back on downward scroll.
- **Full-Screen Safe-Area Flush Bottom Dock (Zero Hollow Cutout)**:
  - Both the bottom search dock and the bottom Live Mini-Video Bar are full-screen safe-area flush: a solid `#000000` fill extends seamlessly through the Home Indicator / bottom safe area with **zero hollow cutout, notch, or rounded deadzone** below the dock. Touchable content respects the safe-area inset while the pure-black surface bleeds edge-to-edge to the physical screen bottom on both iOS and Android.
- **Exit-App Anti-Mistouch Guard**:
  - 3-tier system back handling: close sub-page/overlay → return non-root Pivot to `发现` → on root `发现`, first back press shows non-blocking hairline toast (`"再按一次返回退出应用"`, 2.0s window) and requires a second deliberate press to exit.
- **Scene-Fixed Feed Density**: Discover = frameless dual-column editorial grid; Dynamic = frameless single-column stream.
- **Settings & Profile**: Pure WP frameless typography directly on `#000000` with authentic WP rectangular toggle switches; Settings is reachable **strictly from the `我的` (Profile) → `设置` row** — never from a gear beside the search dock. The `我的` root is decluttered to a small frameless set: account header + switch, `设置`, `插件中心`, `我的收藏`, `历史记录`, `帮助与关于`; geek/engineering knobs never appear on the `我的` root.

### 1.3 Workflow Discipline
- **Web UI Demo Gate**: Before implementing or porting each slice's UI into Makepad 2.0, deliver an interactive HTML/CSS/JS Web UI Demo (`uidemo/`) for user review and sign-off.
- **Pre-Slice Questionnaire**: Before starting every subsequent vertical slice, ask the user targeted questions one-by-one to confirm all open UX/visual details.

### 1.3 Motion & Interaction Rules (Snappy, Interruptible, Optimized)
- **Turnstile Pseudo-3D Offscreen Transition (8B, optimized & interruptible)**:
  - Active page transitions render through an offscreen texture pass (`CachedView` / `DrawQuad` vertex shader perspective `rotateY` projection + directional translation & alpha).
  - **Performance optimization**: Only enable offscreen pass during active transition (`is_animating == true`); idle views render directly with zero extra render-target copies or memory pressure.
  - **Interruptibility**: Transitions track continuous normalized progress, angle, and velocity; rapid back/tab/tap interrupts seamlessly redirect from the current interpolated state with zero lockouts or visual snaps.
  - **Crisp pacing (non-sluggish)**: Tight durations (`press_in` 50–60ms, `press_out` 120ms, `pivot_switch` 180–200ms, `turnstile_in` 200ms, `turnstile_out` 160ms, `sheet_in` 240ms, `sheet_out` 180ms); zero lingering ease tails.
  - **Cold-Launch Ceremony (the one deliberate exception)**: The slow ceremonial first-screen Turnstile wave (`~650–750ms` per item, `~75–80ms` stagger, `~1.1–1.2s` total, see 1.2) intentionally overrides the tight pacing above — it runs once at cold launch; every subsequent interactive navigation keeps the snappy durations.
- **Pivot Boundary (9A)**: Non-looping channels with snappy damped overscroll bounce at the first/last channel.

### 1.4 Player, Danmaku, Guest Flow & Platform Architecture
- **Video Compositing & Native Decode Bridge (13A — High Priority)**: Zero-copy OS-bridged hardware decoding inside Makepad Shader (retains 12-07 Option 1 + 1A: `127.0.0.1` token-authenticated Loopback proxy + `zig-core` ring buffer + `PlaybackBackend` trait; zero Gradle; seamless corners, transitions, and Zig anti-occlusion mask compositing).
  - **iOS Native Bridge**: `AVPlayer` + `AVPlayerItemVideoOutput` -> `CVPixelBuffer` -> `CVMetalTextureCache` zero-copy Metal texture straight into Makepad Shader (zero CPU readback), plus `AVAudioSession` / `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter`.
  - **Android Native Bridge**: Pure NDK `AMediaExtractor` + `AMediaCodec` hardware decode -> zero-copy `ANativeWindow` / `SurfaceTexture` (`OesDecodeSurface` `GL_TEXTURE_EXTERNAL_OES` / Vulkan `AHardwareBuffer`) + low-latency `AAudio` audio-master A/V sync + Foreground `Service` / `MediaSession` (unlocks 4K/60fps/HEVC/AV1/HDR with zero CPU frame copies).
- **Danmaku Controls Deduplication (4A)**: Portrait puts `弹幕开关 + 发弹幕` in the sticky `44dp` tab row directly beneath the 16:9 stage (keeping overlay bottom-right clean for `倍速 / 画质 / 全屏`); landscape restores `弹幕开关 + 发弹幕` on bottom-left.
- **Landscape Top Bar Social Actions (5A/5B Configurable)**: Settings includes a toggle (`横屏顶栏显示赞/币/藏/享`) allowing users to switch between minimal (`返回/标题/听视频/更多`) and BiliPai-style inline social controls (`赞[长按三连]/币/藏/享`).
- **Player L2 Control Center (6A)**: 4-tab half-sheet (`播控 / 弹幕 / 画质与字幕 / 工具`), transforming into a `300dp` right-hand drawer in landscape.
- **Guest Write Continuation (12A)**: Half-sheet login restores the typed danmaku/comment draft into the input field after login so the user taps send deliberately (prevents accidental posting on wrong account).
- **Bottom Live Mini-Video Bar — Option B (Close-to-Mini Default)**: Closing the player collapses by default to a full-screen-safe-area-flush bottom Live Mini-Video Bar (not a bare floating thumbnail). The bar contains, left to right: a **live animated miniature video preview** (continuously decoding the real stream), the **video title**, a `#1BA1E2` **top progress hairline**, a **Play/Pause** button, and an explicit **`×`** dismiss. Tapping the preview or title restores the full Player through the interruptible 3D Turnstile; the explicit `×` ends playback and clears the bar. Solid `#000000` fill bleeds through the bottom safe area with zero hollow cutout (see 1.2 flush-dock rule).
- **BiliPai Six-Method Login Parity (Option B, WebView-Free)**: Lan supports all six BiliPai login flows natively, with no WebView: (1) **Android-HD QR** (default; `android_hd` signing on `x/passport-tv-login/qrcode/*`, `access_token` platform `ANDROID_HD`, unlocks 4K/HDR/1080P60); (2) **Web QR** (`x/passport-login/web/qrcode/*` fallback); (3) **Official TV Scan authorization** (this device authorizes another device via `access_key` + app signing, web `android64` / TV key); (4) **Cookie Import** (raw `Cookie:` header validated against `x/web-interface/nav`); (5) **Encrypted Device Transfer QR** (ECDH/AES-GCM session payload, secrets sealed with Keychain on iOS / Keystore on Android); (6) **SMS + RSA Password** — both gated by a **visible, user-completed Geetest challenge** surfaced through the system browser or a native sheet (the captcha is always solved by the human, **NEVER bypassed or auto-solved**), with the RSA password path routing through the safe-center risk flow when `status = 2`. QR matrices are drawn natively by the pure-Rust `qr_matrix.rs`. Guest drafts (12A) are preserved across any of these methods.
- **Screen-Reader Accessibility**: Deferred until upstream Makepad 2.0 adds native accessibility tree support; MVP still guarantees WCAG AA contrast, text scaling, and Reduce Motion / crisp motion controls.

---

## 2. Vertical-Slice Delivery Roadmap

Each vertical slice delivers end-to-end working functionality across `zig-core` + `bili-core` + `lan-app`, verified on persistent Colab `T4 HIGHMEM` (tests + real Android APK build + UI screenshots) before merging to `main`:

1. **Slice 1 — Foundation, New Visual System, Discover Real Guest Feed, Settings & Interruptible 3D Turnstile**
   - Cargo workspace (`lan-zig-ffi`, `bili-core`, `lan-app`), centralized app metadata, Android native manifest template + `network_security_config.xml`, iOS `Info.plist`.
   - `zig-core` SDK-free static lib + C ABI (`status`, `c_alloc`, `ring_buffer`) + `lan-zig-ffi` cross-compile `build.rs` & RAII wrapper + Zig/Rust tests.
   - `bili-core` WBI dual-channel signing (`GenWebTicket` + `nav` fallback), guest `BiliHttpClient`, Discover APIs (`rcmd`, `popular`, `ranking`, `live` guest feed) + cover downloader with `1/8` pre-blurred background texture generator + `wiremock` tests.
   - `lan-app` Makepad 2.0 OLED/Light Design Tokens, top Metro Pivot (`发现/动态/片库/我的`), single-row `48dp` Metro Pivot (`推荐/热门/分区/直播` + `+1 竖屏`, damped boundary bounce), bottom full-screen safe-area-flush line-only search dock (NO Settings gear), frameless dual-column `PortalList` feed with real Bilibili covers/titles, Settings page (Dark/Light switch, Landscape top-bar social toggle, Motion/Reduce Motion toggle), and the slow ceremonial 3D Turnstile cold-launch prototype.
2. **Slice 2 — Six-Method BiliPai Login Parity, Multi-Account Isolation & Full Search**
   - `bili-core` `AppSign` (`ANDROID_HD`/`TV`/`ANDROID`/`ANDROID64`) and **all six login methods**: Android-HD QR (default, 4K/HDR/1080P60) + Web QR fallback + Official TV-Scan authorization + Cookie import + Encrypted Device-Transfer QR + SMS & RSA Password (phone-region list, Geetest capture, safe-center risk flow, Android-HD token refresh, RSA dependency); plus `SessionStore` (`AES-256-GCM` vault), `SHA-256(SESSDATA)` cookie isolation, `generation` guard, purpose routing (`Main/Recommendation/WatchHistory/Playback`), and Search APIs (trending, suggestions, filtered search).
   - `lan-app` Pure GPU QR matrix login for all QR-based methods (no WebView) + half-sheet guest login overlay with **12A draft preservation**; a **visible, user-completed Geetest challenge** (system browser / native sheet, captcha never bypassed) for SMS & Password; Account switcher; Full Search page from the bottom line-only search bar.
3. **Slice 3 — Video Player, Loopback Proxy, Gestures, Zig Danmaku & Anti-Occlusion Mask**
   - `zig-core` `danmaku_engine` + `mask_parser` (`.webmask` GZIP+SVG & `.mobmask` 1bpp) + `lan-zig-ffi` wrappers.
   - `bili-core` DASH/`durl` playurl + `127.0.0.1` token Loopback proxy + `PlaybackBackend` (`NativeVideoBackend`).
   - `lan-app` Sticky 16:9 / Fullscreen sticky stage / bottom Live Mini-Video Bar (Option B: live preview + title + `#1BA1E2` progress hairline + Play/Pause + `×`), L1 controls + 4-tab L2 sheet/drawer, single-finger brightness/volume/seek/long-press gestures, 120fps GPU danmaku + anti-occlusion mask shader.
4. **Slice 4 — Comments, Nested Replies, Social Writes & Dynamic Feed**
   - `bili-core` Comment/reply/like/coin/fav/share/send-danmaku/dynamic APIs + draft pool.
   - `lan-app` Explicit-sort comments, right-slide nested reply sub-page with local back intercept, single-column Dynamic feed with following avatar strip.
5. **Slice 5 — Background Audio, Library/Offline Cache, Live/Bangumi/Story & Android NDK DASH**
   - `zig-core` `live_codec` (16B BE + bounded Zlib + vendored pure-C MIT `brotli-dec`).
   - `bili-core` Live WS client + HLS proxy + foreground offline DASH cache + Bangumi/Story/Space/Message APIs.
   - `lan-app` Library 4-segment (`历史/追番/收藏/离线`), Live room, Story vertical stream, `AndroidNdkDashBackend`, OS background audio & biometric lock, final pre-release branding & `release.yml`.
6. **Slice 6 — Cross-Platform BiliPai BPX Plugin Compatibility (`crates/lan-plugin-host`) + WP Frameless `插件中心`**
   - New workspace member `crates/lan-plugin-host` (pure Rust, depends on `bili-core`, exposes a `PluginHost` facade to `lan-app`; `zig-core` stays danmaku/mask/live-codec only and holds no plugin logic).
   - **Phase 6a — Pure-Rust BPX v1 (no JS engine)**: `.bpx.json` declarative packages — `feed.pipe` feed/danmaku rule packs, `comment.composer` keyboards, and OLED-safe `theme.skin` (dark tokens + `seekbarAccent` only; light/liquidGlass ignored because Lan is dark-only `#000000`); signed `registry.json` + `revoked.json` (ECDSA P-256 / Ed25519 / RSA over the normalized SHA-256 payload, key pinning, trust statuses `官方`/`已验签`/`未验证`/`已吊销`); SSRF guard (HTTPS-only, per-manifest domain allowlist, block loopback/RFC1918/link-local/`.local`); per-account namespaced storage (64 KiB/value × 128 keys, secret fields sealed with AES-256-GCM). Ships the complete Plugin Center (install/list/toggle/settings).
   - **Phase 6b — Cross-Platform BPX v2 (`.bpx.js`)**: embed QuickJS (`rquickjs`) as a pure interpreter (**zero JIT, so iOS and Android both run natively**); support all **11 slots** (`detail.companion`, `action.menu`, `player.track`, `player.control`, `home.lens`, `channel.feed`, `search.source`, `community.craft`, `comment.composer`, `feed.pipe`, `theme.skin`) with a **frozen `http`/`html`/`crypto`/`storage`/`log` bridge** (`http` → reqwest + SSRF guard, `html` → html5ever/scraper, `crypto` → md5/sha2/hmac/base64, `storage` → per-account directory); sandbox limits **24 MiB memory / 1 MiB stack / CPU timeout** with slot budgets mirroring BiliPai (`home.lens` 5000ms, `player.track` 18000ms); player-control policy (rate clamp `[0.25, 3.0]`, 1500ms cooldown, 3000ms seek dedupe).
   - **WP Frameless `插件中心` UI (Makepad 2.0)**: pure `#000000` + Source Han Sans + `#1BA1E2`, zero rounded gray cards, WP rectangular toggles, no middle dots. Full-screen page reached from `设置` → `插件中心` row (and mirrored from the `我的` root); segments `已安装` / `发现` / `扩展源`; per-plugin trust badge; `审查安装` permission review (network domains, clipboard, openUri, playerControl, storage, draftRead, events); declarative settings DSL renderer (`header/divider/switch/segment/select/slider/text/secret/stringList` with `visibleWhen`); `诊断` ring-buffer log + dry-run + uninstall/revoke/update; interruptible 3D turnstile sheet transitions. All data via Rust `PluginHost` APIs, no WebView.
   - **Out of scope**: Android-only native host features (Cast/DLNA/Gamepad/EyeProtection/Anime4K) are not installable BPX; they remain native host capabilities or are excluded.
