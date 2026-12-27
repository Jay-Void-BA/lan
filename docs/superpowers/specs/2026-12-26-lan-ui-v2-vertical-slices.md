# Lan Mobile Client — Locked UI v2 Design & Vertical-Slice Plan

> **Status**: UI v3 Revised & Locked on 2026-12-26 (Web UI Demo review gate BEFORE porting to Makepad 2.0; ask user before starting every future slice)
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
  - **WP Cold Launch Entrance**: All first-screen components (Main Pivot → Sub-channels → staggered dual-column feed cards) sweep in right-to-left with subtle 3D Turnstile `rotateY` perspective (`~280ms`, immediately interruptible on touch).
  - **3D Turnstile Sub-Pages**: Both **Video Player** AND **Settings** enter/exit via snappy, interruptible 3D perspective `rotateY` Turnstile (`~190ms` in / `~150ms` out, C0-continuous non-ghosting cross-dip).
- **Settings Entry & Classification Logic (BiliPai Reference — UI Remains Pure WP Frameless)**:
  - While Settings UI stays 100% pure frameless WP typography + rectangular switches on `#000000`, the future full Settings entry & category tree follows `jay3-yy/BiliPai` (`SettingsRootCategoryPolicy.kt` — e.g., 界面外观、动效与反馈、播放设置、首页与动态、导航布局、隐私与权限、下载与缓存、帮助与关于; excluding plugins/gamepad/WebDAV).
- **Bottom Borderless Line-Only Search Bar (`发现` Only + Anti-Mistouch)**:
  - Pure **borderless, line-only** bottom search bar (NO pill, NO gray box — just a crisp `1px` bottom hairline snapping to `1.5px #1BA1E2` on focus, minimal search icon + prompt, weak-contrast Settings gear on far right).
  - Appears ONLY on `发现` (fades out on `动态/片库/我的`); reserves bottom safe deadzone above home indicator; ignores drag/scroll movements (`> 8px`) to prevent mistouch; **auto-tucks down on upward feed scroll** and glides back on downward scroll.
- **Exit-App Anti-Mistouch Guard**:
  - 3-tier system back handling: close sub-page/overlay → return non-root Pivot to `发现` → on root `发现`, first back press shows non-blocking hairline toast (`"再按一次返回退出应用"`, 2.0s window) and requires a second deliberate press to exit.
- **Scene-Fixed Feed Density**: Discover = frameless dual-column editorial grid; Dynamic = frameless single-column stream.
- **Settings & Profile**: Pure WP frameless typography directly on `#000000` with authentic WP rectangular toggle switches; Settings reachable from both Discover bottom search line gear AND Profile `设置` row.

### 1.3 Workflow Discipline
- **Web UI Demo Gate**: Before implementing or porting each slice's UI into Makepad 2.0, deliver an interactive HTML/CSS/JS Web UI Demo (`uidemo/`) for user review and sign-off.
- **Pre-Slice Questionnaire**: Before starting every subsequent vertical slice, ask the user targeted questions one-by-one to confirm all open UX/visual details.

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
