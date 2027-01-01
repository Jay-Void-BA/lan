# Slices 7-10: Bilipai Parity Plan

Status: approved spec (additive). Baseline: completed Slices 1-6 at commit `d4d100a`.

## 0. Baseline Facts (verified 2027-01-01)

- `crates/bili-core/src/api/` contains: `common.rs`, `danmaku.rs`, `discover.rs`, `dynamic.rs`, `library.rs`, `live.rs`, `message.rs`, `mod.rs`, `player.rs`, `search.rs`, `social.rs`.
- No `space.rs` yet; Slice 7 adds it.
- `crates/lan-app/src/bridge.rs` `CoreCommand` variants: `LoadChannel`, `FetchCover`, `LoadTrending`, `SearchVideos`, `LoadVideoDetail`, `LoadComments`, `LoadNestedReplies`, `RequestWebQr`, `PollWebQr`, `ImportCookie`, `Logout`.
- `CoreEvent` variants: `ChannelLoaded`, `ChannelFailed`, `CoverLoaded`, `CoverFailed`, `TrendingLoaded`, `TrendingFailed`, `SearchResultsLoaded`, `SearchFailed`, `VideoDetailLoaded`, `VideoDetailFailed`, `DanmakuLoaded`, `CommentsLoaded`, `CommentsFailed`, `NestedRepliesLoaded`, `NestedRepliesFailed`, `QrChallengeReady`, `QrPollUpdated`, `AuthSessionConfirmed`, `AuthFailed`, `LoggedOut`.

## 1. Global Visual and Architecture Invariants

| Area | Invariant |
| --- | --- |
| Color | Pure OLED `#000000` background everywhere; no gray boxes, no shadows |
| Accent | WP Ice Cyan `#1BA1E2` primary; `#E53935` reserved for LIVE/alert states only |
| Text | `Source Han Sans SC` only; zero middle dots anywhere in UI or copy |
| Landscape | Pure `#000000` Story backdrop, full-bleed, no gradients |
| Navigation | Settings lives inside `我的`; bottom bar always shows a visible `开发者` entry |
| Player | Option B live animated mini-video bar; dismiss affordance is a `×` button |
| Makepad | Makepad 2.0 uses `padding: 0` plus explicit `SolidView` active underlines |
| Build | Standalone `crates/lan-app/Cargo.toml`; no cross-crate path coupling |
| Principle | Every Slice 7-10 item is strictly additive on top of `d4d100a` |

## 2. Slice 7 - UP Owner Space, Full Bridge, Two UI Polishes

**Core API: `crates/bili-core/src/api/space.rs` (new)**

| Endpoint | Purpose |
| --- | --- |
| `/x/space/wbi/acc/info` | UP owner profile header, level, signature |
| `/x/space/wbi/arc/search` | UP works with `pubdate` / `click` / `stow` sort plus keyword |
| `/x/relation/stat` | Follower, following, fav counts |
| `/x/polymer/web-dynamic/v1/feed/space` | UP owner dynamic feed |
| `/x/polymer/web-space/seasons_series_list` | UP owner seasons and series |

**Bridge: `crates/lan-app/src/bridge.rs`**

- Wire `SpaceClient` through the existing command/event protocol.
- Wire every existing Slice 4-6 client: `DynamicClient`, `SocialClient`, `MessageClient`, `LibraryClient`, `LiveClient`, `AuthClient` (all 6 methods), `OfflineCacheManager`.
- Wire `SearchClient::fetch_suggest` into the search overlay.
- Wire `lan-plugin-host` live filtering into dynamic and comment streams.

**UI: `crates/lan-app`**

- Metro 3D Turnstile `space_overlay`: header, follow, DM, stats block, three pivots `投稿` / `动态` / `合集`, plus sort and search controls.
- UP owner entries become clickable from Discover, Player, Dynamic, Comments, Live, and Search.
- `LAN_PREVIEW_PAGE=space` enables the Space preview page.
- Polish 1: Developer header shows `< 开发者` as a back affordance.
- Polish 2: Mini-video bar exposes a `×` dismiss button.

## 3. Slice 8 - Daily Main-Line Content Ecosystem

| Feature | API / Data | Notes |
| --- | --- | --- |
| Watch Later | `/x/v2/history/toview` add, delete, clear | Stored alongside existing library rows |
| Following | `/x/relation/followings`, `/followers`, `/blacks`, `/tags` | Four-way relation tabs |
| Multi-tab Search | `video`, `bili_user`, `media_bangumi`, `live_room` | Sort, duration filters, live suggestions |
| Player UGC | `/x/web-interface/archive/related` | Related Videos rail beside UGC Season |
| Discover | `/x/web-interface/ranking/v2`, `/popular/series/one`, `/popular/precious` | Sub-partitions and Popular rankings |
| Comments | Rich bodies: images, emotes, pinned, UP-liked | Plus BV share copy action |

## 4. Slice 9 - Native Zero-Copy Playback, Live WS, Landscape/PiP/Scan

**Native media bridge**

| Platform | Stack |
| --- | --- |
| Android | NDK `AMediaCodec`, `AAudio`, `SurfaceTexture`, `MediaSession` |
| iOS | `AVPlayer`, `CVMetalTextureCache`, `AVAudioSession`, `NowPlaying` |

- Zero-copy decode to the display surface; no intermediate pixel staging.
- Real Bilibili Live WebSocket client wired to `lan_zig_ffi::LivePacketCodec`.
- Codec pipeline: Zlib plus Brotli v3 decompression, 30 second heartbeat, automatic reconnect.
- True landscape fullscreen layout with a 300dp right drawer.
- System PiP hooks for both platforms.
- Camera and gallery QR scan bridge, reusing the existing `RequestWebQr` / `QrChallengeReady` path.

## 5. Slice 10 - Advanced Capability and Cross-Platform Boundary

| Feature | Detail |
| --- | --- |
| SponsorBlock | Skip segment list, plus BPX interop |
| AI Video Summary | `/x/web-interface/view/conclusion/get` |
| WebDAV Backup | AES-256-GCM encrypted backup and restore |
| Casting | DLNA and SSDP discovery and sink handoff |
| Anime4K | Shader pass with gamepad hooks |

**Capability matrix (explicit, no implicit fallbacks)**

| Capability | Android | iOS |
| --- | --- | --- |
| SponsorBlock skip | Yes | Yes |
| AI summary | Yes | Yes |
| WebDAV AES-256-GCM | Yes | Yes |
| DLNA / SSDP cast | Yes | Limited |
| Anime4K shader pass | Yes | No |
| Gamepad hooks | Yes | No |
| Native zero-copy playback | Yes | Yes |
| Live WebSocket WS | Yes | Yes |
| System PiP | Yes | Yes |
| QR scan bridge | Yes | Yes |

## 6. Colab Verification Gates (per Slice)

Every Slice 7-10 closes only when all of the following pass on the clean checkout:

- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `zig build test`
- Makepad PNG visual audit against the invariant table in Section 1
- Signed Android ARM64 APK build and install check

No slice is declared done on partial gates; each gate is re-run after the final change of the slice.

## 7. Summary

Slices 7-10 are strictly additive on `d4d100a`, adding the UP owner Space plus complete bridge wiring in Slice 7, the daily content ecosystem in Slice 8, native zero-copy playback and a real Live WebSocket in Slice 9, and advanced capability plus a bounded cross-platform matrix in Slice 10. Each slice shares the OLED, `#1BA1E2`, `Source Han Sans SC`, zero-middle-dot visual contract and closes only after clippy, tests, zig, Makepad PNG, and signed APK gates all pass.
