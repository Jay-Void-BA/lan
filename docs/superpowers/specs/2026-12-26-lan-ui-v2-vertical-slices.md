# Lan Mobile Client — Locked UI v2 Design & Vertical-Slice Plan

> **Status**: Confirmed by user on 2026-12-26 (22 decisions locked via interactive review)
> **Development Branch**: `feat/lan-v1` (local code editing only, zero local compilation; `git push` -> Colab `T4 HIGHMEM` persistent build/test/UI preview + existing CNB-first dual-track CI)
> **Branding / Release Metadata**: Deferred until pre-release; keep display name (`岚` / `Lan`), bundle ID (`io.github.lan.mobile`), and repo URL (`LAN_REPO_URL`) in a single centralized config module.
> **Supersedes**: Visual/UI sections (Section 8) of [`2026-12-07-lan-mobile-client-design.md`](./2026-12-07-lan-mobile-client-design.md); retains core Rust + Zig + Makepad 2.0 (`15cf31c3a0f67f762acf7c382b8322554b6415d3`) + zero-Gradle Loopback proxy architecture.

---

## 1. Locked Design Decisions

### 1.1 Visual Language & Design Tokens (OLED + MD3 Semantics + Metro + Apple HIG)
- **Full pivot to new visual system**: OLED pure black `#000000` dark canvas, pure white `#FFFFFF` light canvas, low-saturation Cinema Steel Blue accent (`#3A5F8A` light / `#7CA3D1` dark), zero card shadows/elevation, frameless editorial typography.
- **MD3 Semantic Color Roles**:
  | Role | Light | Dark (OLED) |
  | :--- | :--- | :--- |
  | `surface` / `surface_container_lowest` | `#FFFFFF` | `#000000` |
  | `surface_container_low` | `#F7F8FA` | `#0D0E10` |
  | `surface_container` | `#F2F3F5` | `#141518` |
  | `surface_container_high` | `#EBEDF0` | `#1B1D22` |
  | `surface_container_highest` | `#E5E7EB` | `#22242A` |
  | `on_surface` | `#141518` | `#ECEDF0` |
  | `on_surface_variant` | `#5A5F6A` | `#9499A3` |
  | `outline` | `#767B85` | `#686D78` |
  | `outline_variant` | `#DCDFE4` | `#262930` |
  | `primary` / `on_primary` | `#3A5F8A` / `#FFFFFF` | `#7CA3D1` / `#000000` |
  | `primary_container` | `#EBEFF3` | `#0C1015` |
  | `error` / `on_error` | `#B83B3B` / `#FFFFFF` | `#E06C6C` / `#000000` |
- **State Layer & Contrast Fix (10A)**: `Hover 8%`, `Focus 10%`, `Pressed 10%`, `Dragged` = `16%` light / **`12%` dark** (keeps secondary text & accent strictly above WCAG AA `4.5:1`).
- **Corner Radius Scale**: `0 / 4 / 6 / 8 / 16 / 999dp`, zero drop shadows across the entire app (surfaces separated by tonal steps and hairline `0.5–1dp` `outline_variant` dividers).
- **9:16 Cover in 16:9 Slot (11A)**: Background decode thread generates `1/8`–`1/16` downsampled pre-blurred texture cached alongside the cover; shader does single-sample lookup + dark scrim during scroll.

### 1.2 Information Architecture & Navigation
- **Bottom Bar (3A)**: 4 tabs — `发现` / `动态` / `片库` / `我的` (live streams live inside Discover channels; history / bangumi / favorites / offline / audio queue live inside `片库`).
- **Discover Top Bar & Inverted Search (1B + 2A)**:
  - Single-row `48dp` pure canvas top bar: Metro Pivot channels (`推荐 / 热门 / 分区 / 直播`) with right-side peek (no ellipsis) + fixed right `+1 竖屏` button.
  - Bottom `52dp` inverted search bar above the bottom navigation bar (Discover tab only), with a subtle weak-contrast Settings icon on its far right when the mini audio bar is inactive.
  - `我的` page also retains a lightweight Settings entry pointing to the same Settings route.
- **Top Bar Title Anchor (7B)**: Locked `48dp` top bar + `20sp` title on all root pages (no collapsible `26sp` giant header); Metro identity comes from Pivot active bold typography contrast and clean horizontal flow.
- **Scene-Fixed Feed Density**: Discover recommendations/popular = frameless dual-column editorial grid; Dynamic = single-column stream (no single/dual column toggle).

### 1.3 Motion & Interaction Rules (Snappy, Interruptible, Optimized)
- **Turnstile Pseudo-3D Offscreen Transition (8B, optimized & interruptible)**:
  - Active page transitions render through an offscreen texture pass (`CachedView` / `DrawQuad` vertex shader perspective `rotateY` projection + directional translation & alpha).
  - **Performance optimization**: Only enable offscreen pass during active transition (`is_animating == true`); idle views render directly with zero extra render-target copies or memory pressure.
  - **Interruptibility**: Transitions track continuous normalized progress, angle, and velocity; rapid back/tab/tap interrupts seamlessly redirect from the current interpolated state with zero lockouts or visual snaps.
  - **Crisp pacing (non-sluggish)**: Tight durations (`press_in` 50–60ms, `press_out` 120ms, `pivot_switch` 180–200ms, `turnstile_in` 200ms, `turnstile_out` 160ms, `sheet_in` 240ms, `sheet_out` 180ms); zero lingering ease tails.
- **Pivot Boundary (9A)**: Non-looping channels with snappy damped overscroll bounce at the first/last channel.

### 1.4 Player, Danmaku, Guest Flow & Platform Architecture
- **Video Compositing & Native Decode Bridge (13A — High Priority)**: Zero-copy OS-bridged hardware decoding inside Makepad Shader (retains 12-07 Option 1 + 1A: `127.0.0.1` token-authenticated Loopback proxy + `zig-core` ring buffer + `PlaybackBackend` trait; zero Gradle; seamless corners, transitions, and Zig anti-occlusion mask compositing).
  - **iOS Native Bridge**: `AVPlayer` + `AVPlayerItemVideoOutput` -> `CVPixelBuffer` -> `CVMetalTextureCache` zero-copy Metal texture straight into Makepad Shader (zero CPU readback), plus `AVAudioSession` / `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter`.
  - **Android Native Bridge**: Pure NDK `AMediaExtractor` + `AMediaCodec` hardware decode -> zero-copy `ANativeWindow` / `SurfaceTexture` (`OesDecodeSurface` `GL_TEXTURE_EXTERNAL_OES` / Vulkan `AHardwareBuffer`) + low-latency `AAudio` audio-master A/V sync + Foreground `Service` / `MediaSession` (unlocks 4K/60fps/HEVC/AV1/HDR with zero CPU frame copies).
- **Danmaku Controls Deduplication (4A)**: Portrait puts `弹幕开关 + 发弹幕` in the sticky `44dp` tab row directly beneath the 16:9 stage (keeping overlay bottom-right clean for `倍速 / 画质 / 全屏`); landscape restores `弹幕开关 + 发弹幕` on bottom-left.
- **Landscape Top Bar Social Actions (5A/5B Configurable)**: Settings includes a toggle (`横屏顶栏显示赞/币/藏/享`) allowing users to switch between minimal (`返回/标题/听视频/更多`) and BiliPai-style inline social controls (`赞[长按三连]/币/藏/享`).
- **Player L2 Control Center (6A)**: 4-tab half-sheet (`播控 / 弹幕 / 画质与字幕 / 工具`), transforming into a `300dp` right-hand drawer in landscape.
- **Guest Write Continuation (12A)**: Half-sheet login restores the typed danmaku/comment draft into the input field after login so the user taps send deliberately (prevents accidental posting on wrong account).
- **Screen-Reader Accessibility**: Deferred until upstream Makepad 2.0 adds native accessibility tree support; MVP still guarantees WCAG AA contrast, text scaling, and Reduce Motion / crisp motion controls.

---

## 2. Vertical-Slice Delivery Roadmap

Each vertical slice delivers end-to-end working functionality across `zig-core` + `bili-core` + `lan-app`, verified on persistent Colab `T4 HIGHMEM` (tests + real Android APK build + UI screenshots) before merging to `main`:

1. **Slice 1 — Foundation, New Visual System, Discover Real Guest Feed, Settings & Interruptible 3D Turnstile**
   - Cargo workspace (`lan-zig-ffi`, `bili-core`, `lan-app`), centralized app metadata, Android native manifest template + `network_security_config.xml`, iOS `Info.plist`.
   - `zig-core` SDK-free static lib + C ABI (`status`, `c_alloc`, `ring_buffer`) + `lan-zig-ffi` cross-compile `build.rs` & RAII wrapper + Zig/Rust tests.
   - `bili-core` WBI dual-channel signing (`GenWebTicket` + `nav` fallback), guest `BiliHttpClient`, Discover APIs (`rcmd`, `popular`, `ranking`, `live` guest feed) + cover downloader with `1/8` pre-blurred background texture generator + `wiremock` tests.
   - `lan-app` Makepad 2.0 OLED/Light Design Tokens, 4-tab bottom bar (`发现/动态/片库/我的`), single-row `48dp` Metro Pivot (`推荐/热门/分区/直播` + `+1 竖屏`, damped boundary bounce), bottom `52dp` inverted search bar with weak-contrast Settings icon, frameless dual-column `PortalList` feed with real Bilibili covers/titles, Settings page (Dark/Light switch, Landscape top-bar social toggle, Motion/Reduce Motion toggle), and optimized interruptible pseudo-3D offscreen Turnstile transition prototype.
2. **Slice 2 — Auth, Multi-Account Isolation & Full Search**
   - `bili-core` `AppSign`, TV-HD QR + Web QR fallback, Cookie import, `SessionStore` (`AES-256-GCM` vault), `SHA-256(SESSDATA)` cookie isolation, `generation` guard, purpose routing (`Main/Recommendation/WatchHistory/Playback`), and Search APIs (trending, suggestions, filtered search).
   - `lan-app` Pure GPU QR matrix login + half-sheet guest login overlay with draft preservation, Account switcher, Full Search page from bottom inverted search bar.
3. **Slice 3 — Video Player, Loopback Proxy, Gestures, Zig Danmaku & Anti-Occlusion Mask**
   - `zig-core` `danmaku_engine` + `mask_parser` (`.webmask` GZIP+SVG & `.mobmask` 1bpp) + `lan-zig-ffi` wrappers.
   - `bili-core` DASH/`durl` playurl + `127.0.0.1` token Loopback proxy + `PlaybackBackend` (`NativeVideoBackend`).
   - `lan-app` Sticky 16:9 / Fullscreen / 52dp Mini-player, L1 controls + 4-tab L2 sheet/drawer, single-finger brightness/volume/seek/long-press gestures, 120fps GPU danmaku + anti-occlusion mask shader.
4. **Slice 4 — Comments, Nested Replies, Social Writes & Dynamic Feed**
   - `bili-core` Comment/reply/like/coin/fav/share/send-danmaku/dynamic APIs + draft pool.
   - `lan-app` Explicit-sort comments, right-slide nested reply sub-page with local back intercept, single-column Dynamic feed with following avatar strip.
5. **Slice 5 — Background Audio, Library/Offline Cache, Live/Bangumi/Story & Android NDK DASH**
   - `zig-core` `live_codec` (16B BE + bounded Zlib + vendored pure-C MIT `brotli-dec`).
   - `bili-core` Live WS client + HLS proxy + foreground offline DASH cache + Bangumi/Story/Space/Message APIs.
   - `lan-app` Library 4-segment (`历史/追番/收藏/离线`), Live room, Story vertical stream, `AndroidNdkDashBackend`, OS background audio & biometric lock, final pre-release branding & `release.yml`.
