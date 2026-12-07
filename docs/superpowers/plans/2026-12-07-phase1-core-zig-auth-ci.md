# Phase 1: Workspace, Zig Engine, FFI, Auth TDD & CI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver the complete Phase 1 foundation of 「岚」（Lan）: GPL-3.0 Cargo Workspace, zero-dynamic-dependency `zig-core` static engine (danmaku, anti-occlusion mask, live WS Zlib+Brotli codec, media ring buffer), safe `lan-zig-ffi` mobile cross-compile bridge, TDD-verified `bili-core` auth/WBI/multi-account isolation layer ported from `jay3-yy/BiliPai`, minimal Makepad 2.0 mobile smoke shell (`lan-app`), and green GitHub Actions CI producing Android APK + iOS `.ipa`.

**Architecture:** `zig-core/` compiles into a single static archive `libzig_core.a` (bundling vendored pure-C MIT `brotli-dec`) exposed through `include/zig_core.h` and wrapped with RAII types in `crates/lan-zig-ffi` via `build.rs`. `crates/bili-core` is a pure async Rust library (`tokio` + `reqwest` with `rustls`) decoupled from UI and Android/iOS OS APIs through the `SessionStore` trait. `crates/lan-app` depends on pinned upstream `makepad-widgets` (`main` rev `15cf31c3a0f67f762acf7c382b8322554b6415d3`) using native `AndroidManifest.xml.template` and `ios/Info.plist` merging — zero Gradle and zero Makepad fork.

**Tech Stack:** Rust (`stable`, Edition 2021), Zig `0.14.1`, C99 (`brotli-dec` MIT), Makepad 2.0 (`makepad-widgets` rev `15cf31c3a0f67f762acf7c382b8322554b6415d3`), `tokio`, `reqwest` (`rustls-tls-webpki-roots`), `aes-gcm`, `wiremock`, GitHub Actions.

**Spec:** [`docs/superpowers/specs/2026-12-07-lan-mobile-client-design.md`](../specs/2026-12-07-lan-mobile-client-design.md)

## Global Constraints

- **ZERO local compilation / ZERO local toolchain install:** NEVER install `rustc`, `cargo`, `zig`, or Android SDK on the local host and NEVER run local compilation. All `zig build test`, `cargo test`, `cargo clippy`, cross-compile checks, and mobile packaging commands run exclusively in GitHub Actions (`.github/workflows/ci.yml`). Task steps marked "Run in CI" are verified by pushing to the working branch and watching CI output; do not claim green until real CI logs confirm pass.
- **License & attribution (GPL-3.0):** Root `LICENSE` must be GNU GPL v3.0 verbatim; `THIRD_PARTY_NOTICES.md` must credit `jay3-yy/BiliPai` (GPL-3.0), `makepad/makepad` (MIT/Apache-2.0), and `google/brotli` (MIT). Every module ported from `jay3-yy/BiliPai` must include a file-top comment citing the exact BiliPai source file and GPL-3.0.
- **Project naming & identifiers:** Display name `岚` / `Lan`; package/bundle ID `io.github.lan.mobile`; crates `lan-zig-ffi`, `bili-core`, `lan-app`; C ABI prefix `lan_` / `Lan*`; env vars `LAN_ZIG_BIN` and `LAN_REPO_URL`.
- **Platform floors & upstream pin:** Android `minSdk = 26`, `targetSdk = 35` (16KB page-aligned ELF, zero Gradle); iOS `15.0`; upstream `makepad/makepad` pinned strictly to commit `15cf31c3a0f67f762acf7c382b8322554b6415d3` (`default-features = false`).
- **Network TLS on mobile:** `reqwest` MUST use `default-features = false` with `rustls-tls-webpki-roots` (no OpenSSL/native-tls). Android cleartext HTTP MUST be restricted exclusively to `127.0.0.1` and `localhost` via `network_security_config.xml`.
- **Zero dynamic library deps for `zig-core`:** `libzig_core.a` must link with no non-system shared libraries across `aarch64-linux-android`, `aarch64-apple-ios`, and `aarch64-apple-ios-sim`.
- **Complete single-line terminal commands:** Every command in docs, CI, and handoff must be a directly executable complete single-line command without placeholders.

## Review Focus

1. **Delayed cross-account `Set-Cookie` poisoning during rapid switch** (Task 7): An in-flight request frozen on Account A returning `Set-Cookie` after switching to Account B MUST write back only to Account A's `SHA-256(SESSDATA)` jar, never mutate Account B, and be rejected by stale `AccountSessionIdentity.generation`.
2. **Cookie import header injection & failed-validation rollback** (Task 9): Cookie input with CR/LF, forbidden chars (`;`, `"`, `\`, non-`0x21..=0x7E`), missing `SESSDATA`, or expired session MUST fail without touching the currently active account's session or cookie jar.
3. **Hostile live WS compression bomb & corrupt sibling packet** (Task 4): Zlib/Brotli payloads expanding beyond `8 MiB` or nested deeper than `2` MUST return `LAN_ERR_LIMIT_EXCEEDED` without OOM; a corrupt sibling sub-packet MUST be skipped without dropping valid sibling packets in the same frame.
4. **Corrupted on-disk encrypted vault preservation** (Task 7): Truncated or tampered AES-256-GCM vault files MUST return `StoreError::DecryptionFailed` and MUST NOT overwrite or delete the existing ciphertext file on disk.
5. **Degenerate danmaku & mask inputs** (Tasks 3 & 5): Zero `duration_ms`, zero viewport dimensions, backwards `playhead_ms` seek, `.webmask` `count > 20_000`, or GZIP chunk `> 16 MiB` MUST return deterministic empty output or `LanStatus` error codes with zero divide-by-zero, `NaN`, stale track locks, or unbounded allocation.

---

## File Structure Map (Phase 1)

```text
LICENSE                                                          # GPL-3.0 verbatim
THIRD_PARTY_NOTICES.md                                           # BiliPai / Makepad / brotli-dec notices
.gitignore                                                       # target/, zig-out/, .zig-cache/, *.ipa, *.apk
rust-toolchain.toml                                              # stable + mobile targets
Cargo.toml                                                       # Workspace root & pinned dependency versions
.github/workflows/ci.yml                                         # 4 CI jobs (unit, cross-check, Android APK, iOS IPA)
scripts/package-ios-ipa.sh                                       # Packages aarch64-apple-ios binary + Info.plist -> .ipa
zig-core/
  build.zig                                                      # Static lib zig_core (SDK-free C ABI) + brotli-dec C99 + zig build test
  build.zig.zon                                                  # Package manifest (min zig 0.14.1)
  include/zig_core.h                                             # Authoritative C ABI header
  vendor/
    brotli-dec/                                                  # MIT pure-C Brotli decoder sources + LICENSE
    freestanding_inc/                                            # Minimal C99 string.h/stdlib.h shims for SDK-free iOS/Android C cross-compile
  src/
    status.zig                                                   # LanStatus enum (i32)
    c_alloc.zig                                                  # SDK-free Allocator over extern "c" malloc/realloc/free
    ring_buffer.zig                                              # Bounded media ring buffer + Zig unit tests
    danmaku_engine.zig                                           # Track allocator & collision engine + Zig unit tests
    live_codec.zig                                               # 16B BE framing + Zlib/Brotli + Zig unit tests
    mask_parser.zig                                              # .webmask (GZIP+SVG) & .mobmask (1bpp) + Zig unit tests
    lib.zig                                                      # C ABI exports + aggregated test root
crates/
  lan-zig-ffi/
    Cargo.toml
    build.rs                                                     # Cargo TARGET -> Zig -Dtarget cross-compile & static link
    src/{lib.rs,raw.rs,error.rs,danmaku.rs,mask.rs,live_codec.rs,ring_buffer.rs}
    tests/ffi_integration.rs                                     # End-to-end FFI RAII & error tests
  bili-core/
    Cargo.toml
    src/
      lib.rs
      error.rs
      auth/{mod.rs,app_sign.rs,wbi.rs,cookie_import.rs,login.rs}
      session/{mod.rs,types.rs,store.rs,manager.rs}
      http/{mod.rs,headers.rs,client.rs}
    tests/{signing_tests.rs,session_isolation_tests.rs,auth_flows_tests.rs}
  lan-app/
    Cargo.toml                                                   # Makepad 2.0 mobile app metadata (iOS + Android)
    ios/Info.plist                                               # Merged by cargo-makepad (ATS 127.0.0.1/localhost only)
    resources/android/AndroidManifest.xml.template               # Native cargo-makepad manifest override
    resources/android/res/xml/network_security_config.xml        # Cleartext ONLY for 127.0.0.1 & localhost
    src/main.rs                                                  # app_main!(App, font_set: System) smoke shell
```

---

### Task 1: Repository License, Workspace Root, Toolchain & CI Pipeline

**Files:**
- Create: `LICENSE`
- Create: `THIRD_PARTY_NOTICES.md`
- Create: `.gitignore`
- Create: `rust-toolchain.toml`
- Create: `Cargo.toml`
- Create: `.github/workflows/ci.yml`
- Create: `scripts/package-ios-ipa.sh`

**Interfaces:**
- Consumes: none (workspace root).
- Produces:
  - Workspace dependency table inherited by `lan-zig-ffi`, `bili-core`, `lan-app`
  - CI jobs: `zig-and-rust-tests`, `zig-mobile-cross-check`, `build-android-apk`, `build-ios-ipa`
  - `scripts/package-ios-ipa.sh <binary_path> <info_plist_override> <output_ipa_path>`

- [ ] **Step 1: Add GPL-3.0 `LICENSE`, `THIRD_PARTY_NOTICES.md`, `.gitignore`, and `rust-toolchain.toml`**
  - `LICENSE`: verbatim GNU General Public License v3.0 text.
  - `THIRD_PARTY_NOTICES.md`: list `jay3-yy/BiliPai` (`https://github.com/jay3-yy/BiliPai`, GPL-3.0), `makepad/makepad` (`https://github.com/makepad/makepad`, MIT OR Apache-2.0, commit `15cf31c3a0f67f762acf7c382b8322554b6415d3`), and `google/brotli` (`https://github.com/google/brotli`, MIT, decoder-only sources vendored in `zig-core/vendor/brotli-dec/`).
  - `rust-toolchain.toml`: `channel = "stable"`, `components = ["clippy", "rustfmt"]`.
  - `.gitignore`: ignore `/target`, `zig-core/zig-out`, `zig-core/.zig-cache`, `*.apk`, `*.ipa`, `.DS_Store`.

- [ ] **Step 2: Create root workspace `Cargo.toml`**
  - `resolver = "2"`, `members = ["crates/lan-zig-ffi", "crates/bili-core", "crates/lan-app"]`.
  - `[workspace.package]`: `version = "0.1.0"`, `edition = "2021"`, `license = "GPL-3.0-only"`.
  - `[workspace.dependencies]`:
    - `makepad-widgets = { git = "https://github.com/makepad/makepad.git", rev = "15cf31c3a0f67f762acf7c382b8322554b6415d3", default-features = false }`
    - `reqwest = { version = "0.12", default-features = false, features = ["rustls-tls-webpki-roots", "json", "gzip", "stream"] }`
    - `tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time", "fs"] }`
    - `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `thiserror = "2"`, `async-trait = "0.1"`, `md-5 = "0.10"`, `hmac = "0.12"`, `sha2 = "0.10"`, `hex = "0.4"`, `base64 = "0.22"`, `aes-gcm = "0.10"`, `rand = "0.8"`, `uuid = { version = "1", features = ["v4"] }`, `url = "2"`, `wiremock = "0.6"`.

- [ ] **Step 3: Create `scripts/package-ios-ipa.sh` (executable `chmod +x`)**
  - Accepts `<binary_path> <info_plist_override> <output_ipa_path>`.
  - Creates clean temp `Payload/lan-app.app/`, copies `<binary_path>` as `Payload/lan-app.app/lan-app`, writes base `Info.plist` (`CFBundleIdentifier = io.github.lan.mobile`, `CFBundleExecutable = lan-app`, `MinimumOSVersion = 15.0`, `LSRequiresIPhoneOS = true`, `UIRequiredDeviceCapabilities = [arm64]`), merges `<info_plist_override>` via `/usr/libexec/PlistBuddy -c "Merge ..."`, sets `CFBundleShortVersionString` & `CFBundleVersion`, and zips `Payload` into `<output_ipa_path>`.

- [ ] **Step 4: Create `.github/workflows/ci.yml`**
  - Triggers on `push` and `pull_request` (plus `workflow_dispatch`).
  - Pins `ZIG_VERSION: "0.14.1"` and `MAKEPAD_REV: "15cf31c3a0f67f762acf7c382b8322554b6415d3"`.
  - Job 1 `zig-and-rust-tests` (`ubuntu-latest`): install Zig `0.14.1` (`mlugg/setup-zig@v2`) + Rust `stable` (`dtolnay/rust-toolchain@stable` with `clippy`), run `zig build test` in `zig-core/`, run `cargo test --workspace --exclude lan-app`, run `cargo clippy --workspace --exclude lan-app --all-targets -- -D warnings`.
  - Job 2 `zig-mobile-cross-check` (`ubuntu-latest`): install Zig `0.14.1`, run `zig build -Doptimize=ReleaseSafe -Dtarget=aarch64-linux-android`, `zig build -Doptimize=ReleaseSafe -Dtarget=aarch64-apple-ios`, `zig build -Doptimize=ReleaseSafe -Dtarget=aarch64-apple-ios-sim` inside `zig-core/`, verifying each produces non-empty `zig-out/lib/libzig_core.a` and checking undefined symbols via `llvm-nm -u` (allowing only standard libc/compiler-rt symbols, zero third-party `.so`/`.dylib`).
  - Job 3 `build-android-apk` (`ubuntu-latest`, `needs: [zig-and-rust-tests, zig-mobile-cross-check]`): install Zig `0.14.1`, Rust `stable` + `aarch64-linux-android`, install `cargo-makepad` pinned to `--git https://github.com/makepad/makepad.git --rev ${{ env.MAKEPAD_REV }} cargo-makepad`, run `cargo makepad android --abi=aarch64 install-toolchain`, export `LAN_REPO_URL="${{ github.server_url }}/${{ github.repository }}"`, run `cargo makepad android --abi=aarch64 --no-icon build -p lan-app --release`, upload `target/android/makepad-android-apk/lan_app/apk/*.apk` artifact.
  - Job 4 `build-ios-ipa` (`macos-latest`, `needs: [zig-and-rust-tests, zig-mobile-cross-check]`): install Zig `0.14.1`, Rust `stable` + `aarch64-apple-ios` + `aarch64-apple-ios-sim`, install `cargo-makepad` pinned to `MAKEPAD_REV`, export `LAN_REPO_URL="${{ github.server_url }}/${{ github.repository }}"` and `IPHONEOS_DEPLOYMENT_TARGET=15.0`, run `cargo makepad apple ios --org=io.github.lan --app=mobile build -p lan-app --release`, then `cargo build --target aarch64-apple-ios --release -p lan-app`, then `./scripts/package-ios-ipa.sh target/aarch64-apple-ios/release/lan-app crates/lan-app/ios/Info.plist lan-mobile-unsigned.ipa`, upload `.ipa` artifact.

- [ ] **Step 5: Validate workflow YAML & shell syntax locally (no compiler invocation) and commit**
  - Run: `bash -n scripts/package-ios-ipa.sh`
  - Expected: exit 0 with no syntax errors.
  - Commit: `git add LICENSE THIRD_PARTY_NOTICES.md .gitignore rust-toolchain.toml Cargo.toml .github/workflows/ci.yml scripts/package-ios-ipa.sh && git commit -m "chore: initialize Lan GPL-3.0 workspace and CI pipeline"`

---

### Task 2: `zig-core` Build System, C ABI Header & Media Ring Buffer (`ring_buffer.zig`)

**Files:**
- Create: `zig-core/build.zig.zon`
- Create: `zig-core/build.zig`
- Create: `zig-core/include/zig_core.h`
- Create: `zig-core/src/status.zig`
- Create: `zig-core/src/c_alloc.zig`
- Create: `zig-core/src/ring_buffer.zig`
- Create: `zig-core/src/lib.zig`

**Interfaces:**
- Consumes: Zig `0.14.1` `std`.
- Produces (authoritative C ABI in `zig-core/include/zig_core.h`, consumed by Tasks 3–6):
  - `typedef enum LanStatus { LAN_OK = 0, LAN_ERR_INVALID_ARG = -1, LAN_ERR_OUT_OF_RANGE = -2, LAN_ERR_CORRUPT_DATA = -3, LAN_ERR_LIMIT_EXCEEDED = -4, LAN_ERR_OUT_OF_MEMORY = -5, LAN_ERR_CAPACITY = -6 } LanStatus;`
  - `LanRingBuffer* lan_ring_create(size_t capacity_bytes, uint64_t initial_offset);`
  - `void lan_ring_destroy(LanRingBuffer* buf);`
  - `int32_t lan_ring_write(LanRingBuffer* buf, uint64_t stream_offset, const uint8_t* data, size_t len, size_t* out_written);`
  - `int32_t lan_ring_read_at(const LanRingBuffer* buf, uint64_t stream_offset, uint8_t* out_data, size_t len, size_t* out_read);`
  - `int32_t lan_ring_seek_reset(LanRingBuffer* buf, uint64_t new_stream_offset);`
  - `int32_t lan_ring_stats(const LanRingBuffer* buf, LanRingStats* out_stats);` where `LanRingStats { uint64_t start_offset; uint64_t end_offset; size_t buffered_bytes; size_t capacity_bytes; float fill_ratio; }`
  - Forward declarations for `LanDanmaku*`, `LanMask*`, `LanLive*` structs & functions (matching Tasks 3–5).

- [ ] **Step 1: Write `zig-core/include/zig_core.h`, `zig-core/src/status.zig`, and failing Zig tests in `zig-core/src/ring_buffer.zig`**
  - Pin unit tests in `ring_buffer.zig`:
    ```zig
    test "ring_buffer sequential write and range read" {
        // capacity 16, start 100; write "abcdefghij" (10B) at 100;
        // readAt(102, 4) == "cdef"; stats.start_offset == 100, end_offset == 110, buffered_bytes == 10
    }
    test "ring_buffer wraps across physical boundary and evicts oldest bytes" {
        // capacity 8, start 0; write 6B ("012345") at 0; write 6B ("6789ab") at 6;
        // window is now [4, 12); readAt(4, 8) == "456789ab"; readAt(0, 4) returns OutOfRange
    }
    test "ring_buffer seek reset discards stale window and repositions offset" {
        // write [0, 8), seekReset(5000) -> buffered_bytes == 0, start_offset == 5000, end_offset == 5000
    }
    test "ring_buffer rejects zero capacity and non-contiguous future gap" {
        // create(0, 0) returns error.InvalidArg; write at offset != end_offset returns error.OutOfRange
    }
    ```

- [ ] **Step 2: Create `zig-core/build.zig.zon`, `zig-core/build.zig`, `zig-core/src/c_alloc.zig`, and implement `zig-core/src/ring_buffer.zig` & `zig-core/src/lib.zig`**
  - `build.zig` (Zig `0.14.1` `b.createModule` API): builds `libzig_core.a` (`b.addStaticLibrary(.{ .name = "zig_core", .root_module = lib_mod })`) **WITHOUT `linkLibC()`** so `aarch64-apple-ios`, `aarch64-apple-ios-sim`, and `aarch64-linux-android` cross-compile cleanly on `ubuntu-latest` with zero Apple SDK or Android NDK headers; installs `include/zig_core.h` to `zig-out/include/`; wires `b.step("test", ...)` (`b.addTest` + `tests.linkLibC()` on host so C allocator symbols resolve in unit tests).
  - `c_alloc.zig`: thin `std.mem.Allocator` implementation over `extern "c" fn malloc(usize) ?*anyopaque`, `realloc(?*anyopaque, usize) ?*anyopaque`, `free(?*anyopaque) void` (16-byte aligned wrapper storing original pointer for arbitrary Zig alignment); resolved automatically by system libc when linked into any Rust binary (Android Bionic, iOS `libSystem`, Linux glibc).
  - `RingBuffer`: contiguous fixed backing slice allocated once at `create`; circular write cursor `(stream_offset - start_offset + head_idx) % capacity`; evicts oldest bytes when `buffered + len > capacity` (if `len > capacity`, keeps trailing `capacity` bytes and advances `start_offset`); `readAt` returns exact contiguous bytes available from `stream_offset` up to `end_offset`.
  - `lib.zig`: uses `c_alloc.allocator` for opaque C handles, catches all Zig errors into `LanStatus`, guards null pointers with `LAN_ERR_INVALID_ARG`.

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions `zig-and-rust-tests`): `zig build test` inside `zig-core/`.
  - Expected: All 4 `ring_buffer` tests PASS.

- [ ] **Step 4: Commit**
  - `git add zig-core/build.zig.zon zig-core/build.zig zig-core/include/zig_core.h zig-core/src/status.zig zig-core/src/c_alloc.zig zig-core/src/ring_buffer.zig zig-core/src/lib.zig && git commit -m "feat(zig-core): add C ABI header, SDK-free build system, and media ring buffer"`

---

### Task 3: `zig-core` High-FPS Danmaku Track & Collision Engine (`danmaku_engine.zig`)

**Files:**
- Create: `zig-core/src/danmaku_engine.zig`
- Modify: `zig-core/src/lib.zig` (add `lan_danmaku_*` exports and test import)

**Interfaces:**
- Consumes: `LanStatus` from `status.zig`, ABI structs from `zig_core.h`.
- Produces:
  - `LanDanmakuInput { uint64_t id; uint32_t start_ms; uint32_t duration_ms; uint8_t mode; uint8_t weight; uint16_t _pad; uint32_t color_rgb; float font_px; float measured_width; }`
  - `LanDanmakuViewport { float width; float height; float line_height; float top_margin; float area_ratio; uint32_t density_limit; float speed_scale; }`
  - `LanDanmakuPlacement { uint64_t id; float x; float y; float width; float height; uint32_t color_rgb; float alpha; uint8_t mode; uint8_t _pad[3]; }`
  - `LanDanmakuEngine* lan_danmaku_create(void);`
  - `void lan_danmaku_destroy(LanDanmakuEngine* engine);`
  - `int32_t lan_danmaku_configure(LanDanmakuEngine* engine, const LanDanmakuViewport* viewport);`
  - `int32_t lan_danmaku_load(LanDanmakuEngine* engine, const LanDanmakuInput* items, size_t count);`
  - `int32_t lan_danmaku_seek(LanDanmakuEngine* engine, uint32_t playhead_ms);`
  - `int32_t lan_danmaku_step(LanDanmakuEngine* engine, uint32_t playhead_ms, LanDanmakuPlacement* out_items, size_t max_items, size_t* out_count);`

- [ ] **Step 1: Write failing unit tests in `zig-core/src/danmaku_engine.zig`**
  - Pin unit tests (including Review Focus #5):
    ```zig
    test "scrolling danmaku collision checks tail clearance and catch-up speed" {
        // viewport 400x300, line_height 24, area_ratio 0.5 (6 tracks), speed_scale 1.0
        // d1: start=0, dur=6000, width=100 (speed = 500/6000 px/ms)
        // d2: start=1500, dur=4000, width=300 (speed = 700/4000 px/ms -> would catch d1 before left edge!)
        // step(1600) MUST place d1 on track 0 (y=top_margin) and d2 on track 1 (y=top_margin+24), never overlapping
    }
    test "top and bottom fixed danmaku allocate distinct tracks and release after duration" {
        // mode=5 (top) and mode=4 (bottom) centered at x = (viewport.width - measured_width) * 0.5
        // overlapping timestamps stack vertically; after start_ms + duration_ms track is reusable
    }
    test "density limit retains higher weight danmaku when saturated" {
        // density_limit=2 with 3 simultaneous items (weights 1, 9, 5) -> step emits exactly 2 items (ids with weight 9 and 5)
    }
    test "backwards seek clears prior track locks deterministically" {
        // step(10_000) -> seek(1_000) -> step(1_000) produces identical placements to fresh step(1_000)
    }
    test "degenerate zero duration and zero viewport never produce NaN or divide by zero" {
        // configure with width<=0 or line_height<=0 returns LAN_ERR_INVALID_ARG
        // item with duration_ms==0 is skipped; all emitted x/y/alpha are finite (!std.math.isNan)
    }
    ```

- [ ] **Step 2: Implement `DanmakuEngine` in `zig-core/src/danmaku_engine.zig` and export C ABI in `zig-core/src/lib.zig`**
  - `load`: copies inputs into engine-owned buffer, sorts stably by `(start_ms ASC, weight DESC, id ASC)`, clears active assignments.
  - Collision rule for rolling (`mode == 1`) track reuse against active occupant `prev`:
    1. Right tail of `prev` has cleared right edge + horizontal margin (`prev_x(t) + prev.width + 16.0 <= viewport.width`), AND
    2. Catch-up safety: time until `prev` leaves screen (`prev_remaining_ms`) satisfies `new_speed * prev_remaining_ms <= viewport.width - 16.0` (so `new` head never overtakes `prev` tail before `prev` exits left).
  - Track pools: separate rolling tracks (from `top_margin` downwards within `height * area_ratio`), top-fixed tracks (`mode == 5`, top-down), bottom-fixed tracks (`mode == 4`, bottom-up).
  - Backwards `playhead_ms < last_playhead_ms` automatically triggers internal reset + window replay (scanning back `max_duration_ms`) so seek is always deterministic without extra allocations per frame.
  - Pre-allocate active slot array inside `DanmakuEngine` so `step()` performs zero heap allocations on steady-state frames.

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions): `zig build test` in `zig-core/`.
  - Expected: All `ring_buffer` and `danmaku_engine` tests PASS.

- [ ] **Step 4: Commit**
  - `git add zig-core/src/danmaku_engine.zig zig-core/src/lib.zig && git commit -m "feat(zig-core): implement high-fps danmaku track and collision engine"`

---

### Task 4: `zig-core` Live WebSocket Binary Codec with Zlib + Pure-C Brotli (`live_codec.zig`)

**Files:**
- Create: `zig-core/vendor/brotli-dec/` (upstream MIT `google/brotli` `c/common/*.{c,h}`, `c/dec/*.{c,h}`, `c/include/brotli/*.h`, and `LICENSE`)
- Create: `zig-core/vendor/freestanding_inc/` (`string.h`, `stdlib.h`, `assert.h` minimal C99 declarations over standard `memcpy`/`memset`/`memmove`/`malloc`/`free` symbols so `brotli-dec` compiles cleanly for `aarch64-ios` & `aarch64-linux-android` without OS SDK headers)
- Create: `zig-core/src/live_codec.zig` (GPL-3.0 header citing `jay3-yy/BiliPai` `app/src/main/java/com/android/purebilibili/core/network/socket/DanmakuProtocol.kt`)
- Modify: `zig-core/build.zig` (compile `vendor/brotli-dec` C99 sources into both static lib and test artifact)
- Modify: `zig-core/src/lib.zig` (export `lan_live_encode`, `lan_live_decode`, `lan_live_packet_list_free` + test import)

**Interfaces:**
- Consumes: `LanStatus` from `status.zig`, `BrotliDecoderDecompress` / streaming `BrotliDecoderDecompressStream` from `brotli/decode.h`.
- Produces:
  - Constants: `HEADER_LEN = 16`, `MAX_FRAME_BYTES = 2 * 1024 * 1024`, `MAX_DECOMPRESSED_BYTES = 8 * 1024 * 1024`, `MAX_PACKET_BODY_BYTES = 256 * 1024`, `MAX_PACKETS_PER_FRAME = 4096`, `MAX_COMPRESSION_DEPTH = 2`.
  - `LanLivePacket { uint16_t proto_ver; uint16_t _pad; uint32_t op; uint32_t seq; uint32_t body_len; const uint8_t* body_ptr; }`
  - `LanLivePacketList { LanLivePacket* packets; size_t count; void* _arena_opaque; }`
  - `int32_t lan_live_encode(uint16_t proto_ver, uint32_t op, uint32_t seq, const uint8_t* body, size_t body_len, uint8_t* out_buf, size_t out_cap, size_t* out_len);`
  - `int32_t lan_live_decode(const uint8_t* frame, size_t frame_len, LanLivePacketList* out_list);`
  - `void lan_live_packet_list_free(LanLivePacketList* list);`

- [ ] **Step 1: Vendor MIT pure-C `brotli-dec` sources & freestanding C99 shims, and wire C compilation in `zig-core/build.zig`**
  - Add only decoder + common sources (`c/common/constants.c`, `context.c`, `dictionary.c`, `platform.c`, `shared_dictionary.c`, `transform.c`, `c/dec/bit_reader.c`, `decode.c`, `huffman.c`, `state.c`) and headers (`c/include/brotli/*.h`) with `-std=c99 -DBROTLI_BUILD_PORTABLE -DBROTLI_ENABLE_LOG=0 -fno-sanitize=undefined` in `build.zig` for both `lib_mod` and `test_mod`.
  - Add `vendor/freestanding_inc/` (`string.h`, `stdlib.h`, `assert.h`) to `lib_mod` include path (not `test_mod`, which uses host libc) so `aarch64-ios`, `aarch64-ios-simulator`, and `aarch64-linux-android` compile C99 `brotli-dec` cleanly on Linux CI with zero external SDK headers.

- [ ] **Step 2: Write failing unit tests in `zig-core/src/live_codec.zig`**
  - Pin unit tests (including Review Focus #3):
    ```zig
    test "encode and decode auth, heartbeat, popularity, and JSON packets" {
        // encode(proto_ver=1, op=7, seq=1, "{\"roomid\":1}") -> 16B BE header (total_len=28, head_len=16) + body
        // decode returns 1 packet with exact op/proto_ver/seq/body
    }
    test "decode proto_ver=2 Zlib compressed multi-packet batch" {
        // pack 2 JSON packets, zlib-compress into proto_ver=2 frame -> decode yields both JSON bodies intact
    }
    test "decode proto_ver=3 Brotli compressed multi-packet batch" {
        // fixture: valid Brotli-compressed payload containing 2 binary sub-packets wrapped in proto_ver=3 frame
        // decode yields both sub-packets intact
    }
    test "reject frame exceeding 2MB and Zlib/Brotli bomb exceeding 8MB" {
        // compressed payload expanding to > 8 MiB returns error.LimitExceeded without allocating > 8 MiB
    }
    test "reject compression nesting deeper than 2" {
        // depth 3 nested Zlib frame returns error.LimitExceeded
    }
    test "corrupt sibling sub-packet is skipped without losing valid siblings" {
        // frame contains: [valid packet A][corrupt header packet B (head_len=99)][valid packet C]
        // or [valid packet A][body > 256KB packet B][valid packet C] -> decode returns [A, C]
    }
    ```

- [ ] **Step 3: Implement `zig-core/src/live_codec.zig` and C ABI exports in `zig-core/src/lib.zig`**
  - Bounded streaming decompression:
    - For `proto_ver == 2` (Zlib): read via `std.compress.flate.decompressor` in fixed 16KB chunks, aborting immediately with `error.LimitExceeded` once cumulative output across the entire `lan_live_decode` call exceeds `MAX_DECOMPRESSED_BYTES` (`8 MiB`).
    - For `proto_ver == 3` (Brotli): stream via `BrotliDecoderCreateInstance` + `BrotliDecoderDecompressStream` in 16KB chunks with the same cumulative `8 MiB` budget and `defer BrotliDecoderDestroyInstance`.
  - Arena ownership: store a heap-allocated `std.heap.ArenaAllocator` pointer inside `LanLivePacketList._arena_opaque`; all packet slices and the `packets` array live in that arena and are freed in one call inside `lan_live_packet_list_free`.
  - Corrupt-sibling resilience: when iterating concatenated packets inside a buffer, if `total_len >= 16` and `offset + total_len <= buf.len` but `head_len < 16 || head_len > total_len || body_len > MAX_PACKET_BODY_BYTES`, advance `offset += total_len` and continue so valid sibling packets are preserved; if `total_len < 16 || offset + total_len > buf.len`, stop scanning the truncated tail without discarding already-decoded preceding packets.

- [ ] **Step 4: CI verification command**
  - Run (in GitHub Actions): `zig build test` in `zig-core/`.
  - Expected: All `live_codec` tests (including Zlib, Brotli, bombs, and corrupt sibling recovery) PASS.

- [ ] **Step 5: Commit**
  - `git add zig-core/vendor/brotli-dec zig-core/vendor/freestanding_inc zig-core/build.zig zig-core/src/live_codec.zig zig-core/src/lib.zig && git commit -m "feat(zig-core): implement live WS codec with bounded Zlib and vendored Brotli"`

---

### Task 5: `zig-core` Anti-Occlusion Mask Parser & Rasterizer (`mask_parser.zig`)

**Files:**
- Create: `zig-core/src/mask_parser.zig` (GPL-3.0 header citing `jay3-yy/BiliPai` `WebMaskParser.kt`)
- Modify: `zig-core/src/lib.zig` (export `lan_mask_*` functions + test import)

**Interfaces:**
- Consumes: `LanStatus` from `status.zig`, `std.compress.flate` (GZIP) and `std.base64`.
- Produces:
  - Constants: `MAGIC = "MASK"`, `WEBMASK_MAX_CHUNKS = 20_000`, `WEBMASK_MAX_CHUNK_DECOMPRESSED = 16 * 1024 * 1024`.
  - `LanMaskFormat { LAN_MASK_WEBMASK = 1, LAN_MASK_MOBMASK = 2 }`
  - `LanMaskDecoder* lan_mask_create(void);`
  - `void lan_mask_destroy(LanMaskDecoder* decoder);`
  - `int32_t lan_mask_load(LanMaskDecoder* decoder, uint8_t format, const uint8_t* data, size_t len);`
  - `int32_t lan_mask_rasterize_at(LanMaskDecoder* decoder, uint32_t playhead_ms, uint32_t out_width, uint32_t out_height, uint8_t* out_alpha_r8, size_t out_len, uint8_t* out_has_mask);`

- [ ] **Step 1: Write failing unit tests in `zig-core/src/mask_parser.zig`**
  - Pin unit tests (including Review Focus #5):
    ```zig
    test "webmask parses MASK header, index, GZIP chunk, and inverts SVG cutout to R8 occlusion" {
        // Build valid .webmask: "MASK" + version=1 + codec=0 + count=1 (16B header)
        // + 16B index (startTimeMs=0, offset=32) + GZIP([12B frame header: data_len, 0, time_ms=500]
        // + "<svg viewBox=\"0 0 100 100\"><path d=\"M0 0 H100 V100 H0 Z M25 25 H75 V75 H25 Z\"/></svg>")
        // Notice CSS mask semantics: outer filled rect = show danmaku (0x00), inner hole [25..75] = person occlusion (0xFF)!
        // rasterize_at(500, 100, 100): pixel(10,10) == 0x00 (clear), pixel(50,50) == 0xFF (occluded)
    }
    test "webmask decodes data:image/svg+xml;base64, frame payloads" {
        // Same SVG encoded with "data:image/svg+xml;base64," prefix -> identical occlusion pixel assertion
    }
    test "mobmask unpacks 1bpp bitmap frames to R8 buffer" {
        // 8x2 1bpp frame (0xF0, 0x0F) -> top-left 4 pixels 0xFF, top-right 4 pixels 0x00, bottom-left 4 0x00, bottom-right 4 0xFF
    }
    test "webmask rejects invalid magic, count > 20000, and GZIP chunk > 16MB" {
        // invalid magic -> error.CorruptData; count = 20_001 -> error.LimitExceeded; oversize gzip -> error.LimitExceeded
    }
    ```

- [ ] **Step 2: Implement `MaskDecoder` in `zig-core/src/mask_parser.zig` and C ABI exports in `zig-core/src/lib.zig`**
  - `.webmask` parser:
    - Validate `len >= 16`, magic `"MASK"`, BE `version == 1`, BE `count <= 20_000`, and `16 + count * 16 <= len`.
    - Store copied byte slice + parsed index entries; on `rasterize_at(playhead_ms)`, binary-search chunk index, cache the currently decompressed chunk in `decoder` (bounded GZIP inflate `<= 16 MiB`), binary-search `12B` frames `(data_len: u32, reserved: u32, time_ms: u32)` for latest `frame.time_ms <= playhead_ms`.
    - SVG payload handling: if starts with `data:image/svg+xml;base64,`, Base64-decode first; parse `viewBox` (default `0 0 width height`) and `<path d="...">` (`M/m/L/l/H/h/V/v/C/c/Q/q/Z/z`, flattening Bezier curves to line segments) plus `<rect>`/`<polygon>` primitives; run even-odd scanline rasterizer into `out_alpha_r8`, then invert (`pixel = 255 - svg_coverage`) so `0xFF` represents person-occluded pixels matching BiliPai CSS `mask-image` semantics.
  - `.mobmask` parser:
    - Validate `"MASK"` header + frame dimensions (`width`, `height`) and per-frame `1bpp` packed bitmaps; expand MSB-first bits into target `out_width x out_height` via nearest-neighbor scaling (`1 -> 0xFF`, `0 -> 0x00`).

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions): `zig build test` in `zig-core/`.
  - Expected: All `zig-core` tests across all 4 subsystems PASS.

- [ ] **Step 4: Commit**
  - `git add zig-core/src/mask_parser.zig zig-core/src/lib.zig && git commit -m "feat(zig-core): implement webmask SVG and mobmask 1bpp rasterizer"`

---

### Task 6: Safe Rust FFI Bridge (`crates/lan-zig-ffi`) with Mobile Cross-Compilation `build.rs`

**Files:**
- Create: `crates/lan-zig-ffi/Cargo.toml`
- Create: `crates/lan-zig-ffi/build.rs`
- Create: `crates/lan-zig-ffi/src/lib.rs`
- Create: `crates/lan-zig-ffi/src/raw.rs`
- Create: `crates/lan-zig-ffi/src/error.rs`
- Create: `crates/lan-zig-ffi/src/ring_buffer.rs`
- Create: `crates/lan-zig-ffi/src/danmaku.rs`
- Create: `crates/lan-zig-ffi/src/live_codec.rs`
- Create: `crates/lan-zig-ffi/src/mask.rs`
- Create: `crates/lan-zig-ffi/tests/ffi_integration.rs`

**Interfaces:**
- Consumes: `zig-core/include/zig_core.h` & `libzig_core.a` produced by `zig build`.
- Produces (public Rust API consumed by `bili-core` and `lan-app`):
  - `ZigError`: `InvalidArg`, `OutOfRange`, `CorruptData`, `LimitExceeded`, `OutOfMemory`, `Capacity`, `Unknown(i32)`
  - `MediaRingBuffer`: `new(capacity: usize, initial_offset: u64) -> Result<Self, ZigError>`, `write(&mut self, offset: u64, data: &[u8]) -> Result<usize, ZigError>`, `read_at(&self, offset: u64, dst: &mut [u8]) -> Result<usize, ZigError>`, `seek_reset(&mut self, new_offset: u64) -> Result<(), ZigError>`, `stats(&self) -> Result<RingStats, ZigError>`
  - `DanmakuEngine`: `new() -> Result<Self, ZigError>`, `configure(&mut self, vp: DanmakuViewport) -> Result<(), ZigError>`, `load(&mut self, items: &[DanmakuInput]) -> Result<(), ZigError>`, `seek(&mut self, playhead_ms: u32) -> Result<(), ZigError>`, `step(&mut self, playhead_ms: u32, out: &mut [DanmakuPlacement]) -> Result<usize, ZigError>`
  - `LivePacketCodec`: `encode(proto_ver: u16, op: u32, seq: u32, body: &[u8]) -> Result<Vec<u8>, ZigError>`, `decode(frame: &[u8]) -> Result<Vec<LivePacket>, ZigError>`
  - `MaskDecoder`: `new() -> Result<Self, ZigError>`, `load(&mut self, format: MaskFormat, data: &[u8]) -> Result<(), ZigError>`, `rasterize_at(&mut self, playhead_ms: u32, width: u32, height: u32, out_r8: &mut [u8]) -> Result<bool, ZigError>`

- [ ] **Step 1: Write failing FFI integration tests in `crates/lan-zig-ffi/tests/ffi_integration.rs`**
  - Tests to pin:
    - `ring_buffer_roundtrip_and_zero_capacity_error`: write, range read, seek reset, verify `MediaRingBuffer::new(0, 0)` returns `Err(ZigError::InvalidArg)`.
    - `danmaku_engine_step_and_backwards_seek`: configure viewport, load 2 colliding scrolling items, `step()` returns 2 distinct tracks with finite coordinates; `seek(0)` resets cleanly.
    - `live_codec_encode_decode_roundtrip_and_empty_error`: `encode(1, 7, 1, b"{}")` -> `decode(&bytes)` recovers exact op/seq/body; truncated 4B frame returns `Err(ZigError::CorruptData)`.
    - `mask_decoder_mobmask_and_invalid_magic`: load valid `mobmask` -> `rasterize_at` returns `Ok(true)` with expected `0xFF`/`0x00` bytes; invalid bytes return `Err(ZigError::CorruptData)`.

- [ ] **Step 2: Implement `crates/lan-zig-ffi/build.rs`**
  - Resolve `zig_bin = env::var("LAN_ZIG_BIN").unwrap_or_else(|_| "zig".into())`.
  - Map `CARGO_CFG_TARGET_OS` / `TARGET`:
    - `aarch64-apple-ios` -> `aarch64-ios`
    - `aarch64-apple-ios-sim` -> `aarch64-ios-simulator`
    - `aarch64-linux-android` -> `aarch64-linux-android`
    - `x86_64-linux-android` -> `x86_64-linux-android`
    - host Linux/macOS targets -> omit `-Dtarget` (`native`)
  - Map Cargo `PROFILE`: `"release"` -> `ReleaseFast` (or `ReleaseSafe`), `"debug"` -> `Debug`.
  - Invoke `zig build --prefix <OUT_DIR>/zig-out --cache-dir <OUT_DIR>/zig-cache --global-cache-dir <OUT_DIR>/zig-global-cache` inside `../../zig-core` so parallel Cargo targets never contend on `zig-core/zig-out`.
  - Emit `cargo:rustc-link-search=native=<OUT_DIR>/zig-out/lib`, `cargo:rustc-link-lib=static=zig_core`, and `cargo:rerun-if-changed` for `zig-core/build.zig`, `zig-core/src`, `zig-core/include`, `zig-core/vendor`.

- [ ] **Step 3: Implement `raw.rs`, `error.rs`, and safe RAII wrappers (`ring_buffer.rs`, `danmaku.rs`, `live_codec.rs`, `mask.rs`, `lib.rs`)**
  - Each wrapper stores `NonNull<raw::Lan*>` and calls `lan_*_destroy` in `impl Drop`; `LivePacketCodec::decode` uses a local `Drop` guard around `LanLivePacketList` so `lan_live_packet_list_free` always runs even on panic.
  - Mark `Send` where thread-safe (each opaque Zig handle owns independent state with no global mutable state).

- [ ] **Step 4: CI verification command**
  - Run (in GitHub Actions): `cargo test -p lan-zig-ffi` and `cargo clippy -p lan-zig-ffi --all-targets -- -D warnings`.
  - Expected: All 4 FFI integration tests PASS with zero clippy warnings.

- [ ] **Step 5: Commit**
  - `git add crates/lan-zig-ffi && git commit -m "feat(lan-zig-ffi): add mobile cross-compile build.rs and safe RAII wrappers"`

---

### Task 7: `crates/bili-core` Session Persistence, Multi-Account Isolation, Purpose Routing & HTTP Policy

**Files:**
- Create: `crates/bili-core/Cargo.toml`
- Create: `crates/bili-core/src/lib.rs`
- Create: `crates/bili-core/src/error.rs`
- Create: `crates/bili-core/src/session/mod.rs`
- Create: `crates/bili-core/src/session/types.rs` (citing `jay3-yy/BiliPai` `AccountCookieSession.kt`, `AccountPurpose.kt`)
- Create: `crates/bili-core/src/session/store.rs` (citing `jay3-yy/BiliPai` `AccountSessionStore.kt`, `SessionStorageCipher.kt`)
- Create: `crates/bili-core/src/session/manager.rs` (citing `jay3-yy/BiliPai` `AccountPurposeRouting.kt`, `BuvidManager.kt`, `AccountScopedRequests.kt`)
- Create: `crates/bili-core/src/http/mod.rs`
- Create: `crates/bili-core/src/http/headers.rs` (citing `jay3-yy/BiliPai` `BilibiliRequestHeaderPolicy.kt`)
- Create: `crates/bili-core/src/http/client.rs` (citing `jay3-yy/BiliPai` `ApiClient.kt`)
- Create: `crates/bili-core/tests/session_isolation_tests.rs`

**Interfaces:**
- Consumes: workspace deps (`tokio`, `reqwest`, `serde`, `aes-gcm`, `sha2`, `hex`, `base64`, `uuid`, `url`, `async-trait`, `thiserror`).
- Produces (consumed by Tasks 8 & 9):
  - `CoreError`, `StoreError`
  - `CookieMap = BTreeMap<String, String>`
  - `AccessTokenPlatform`: `AndroidHd`, `Tv`, `Android`, `Android64` (`as_str()` -> `"android_hd"`, `"tv"`, `"android"`, `"android64"`)
  - `PersistedWbiKeys { pub img_key: String, pub sub_key: String, pub expires_at_ms: u64 }`
  - `AccountSessionIdentity { pub mid: Option<u64>, pub generation: u64 }`
  - `AccountPurpose { Main, Recommendation, WatchHistory, Playback }`
  - `AccountCookieSession { pub mid: u64, pub uname: String, pub face: String, pub is_vip: bool, pub storage_key: String, pub access_token: Option<String>, pub refresh_token: Option<String>, pub access_token_platform: Option<AccessTokenPlatform>, pub buvid3: String }`
  - `SessionVault { pub active_mid: Option<u64>, pub accounts: Vec<AccountCookieSession>, pub purpose_routes: BTreeMap<AccountPurpose, u64> }`
  - `storage_key_for_sessdata(sess_data: &str) -> String` (lowercase hex `SHA-256(sess_data)`)
  - `#[async_trait] pub trait SessionStore: Send + Sync` (exact 7 methods from spec section 4.4: `load_vault`, `save_vault`, `load_cookie_jar`, `save_cookie_jar`, `delete_cookie_jar`, `load_wbi_cache`, `save_wbi_cache`)
  - `MemorySessionStore`, `FileCipherSessionStore::new(dir: PathBuf, master_key: [u8; 32])`
  - `SessionManager`: `load(store: Arc<dyn SessionStore>)`, `store(&self) -> Arc<dyn SessionStore>`, `current_identity() -> AccountSessionIdentity`, `is_current_identity(expected: AccountSessionIdentity) -> bool`, `upsert_and_activate(session, cookies) -> Result<AccountSessionIdentity, CoreError>`, `switch_active(mid: u64) -> Result<AccountSessionIdentity, CoreError>`, `logout_active() -> Result<AccountSessionIdentity, CoreError>`, `set_purpose_route(purpose, Option<u64>)`, `freeze_session_for(purpose: AccountPurpose) -> FrozenSession`, `apply_set_cookie_to_frozen(&self, frozen: &FrozenSession, cookies: &[(String, String)]) -> Result<(), CoreError>`, `mark_wuzhi_activated(storage_key: &str) -> bool` (returns `true` at most once per session per process)
  - `compute_aurora_eid(mid: u64) -> String` (unpadded Base64 of ASCII `mid` XOR `"ad1va46a7lza"`)
  - `is_bilibili_domain(host: &str) -> bool`
  - `rewrite_watch_history_form(form: &mut Vec<(String, String)>, cookies: &CookieMap, mid: u64)`
  - `BiliHttpClient`: `execute_with_purpose(...)`, `execute_with_explicit_cookie(...)`, `guest_get(...)`

- [ ] **Step 1: Write failing isolation, encryption, header & routing tests in `crates/bili-core/tests/session_isolation_tests.rs`**
  - Pin unit tests (including Review Focus #1 & #4):
    - `file_cipher_store_roundtrip_and_corrupt_ciphertext_not_overwritten`: save vault with `FileCipherSessionStore`, reload with same key succeeds; corrupt ciphertext bytes on disk -> `load_vault()` returns `Err(StoreError::DecryptionFailed)` AND corrupted file bytes remain intact on disk (not zeroed/deleted).
    - `delayed_set_cookie_after_account_switch_never_poisons_new_account` (Review Focus #1): activate Account A (`mid=1001`, `SESSDATA=sa`), freeze session for request A, switch active to Account B (`mid=2002`, `SESSDATA=sb`) verifying `generation` increments, then apply delayed `Set-Cookie: bili_jct=from_a_late` to frozen session A -> Account A's jar gets `bili_jct=from_a_late`, Account B's jar is untouched, and `manager.is_current_identity(identity_a)` is `false`.
    - `purpose_routing_and_watch_history_form_rewrite`: route `Playback -> mid 2002`, `WatchHistory -> mid 2002`, `Main -> mid 1001`; verify `freeze_session_for(Playback)` returns 2002, `freeze_session_for(Main)` returns 1001, and `rewrite_watch_history_form` replaces `csrf`, `csrf_token`, and `mid` with 2002's `bili_jct` and `2002`.
    - `aurora_eid_and_domain_scoped_headers`: verify `compute_aurora_eid(123456)` equals exact unpadded Base64 of `b"123456" ^ b"ad1va46a7lza"`; verify `playurl` request gets `User-Agent: Dart/3.6 (dart:io)`, `app-key: android64`, `x-bili-aurora-zone: sh001`, `x-bili-mid`, `x-bili-aurora-eid`; verify non-Bilibili host (`https://example.com/`) gets ZERO `Cookie` and ZERO `Referer`.
    - `ex_climb_wuzhi_activates_at_most_once_per_session_and_guest_client_uses_ephemeral_buvid3`: second `mark_wuzhi_activated(key)` returns `false`; `guest_get` sends generated `{uuid}infoc` `buvid3` without touching stored jars.

- [ ] **Step 2: Implement `Cargo.toml`, `lib.rs`, `error.rs`, `session/{types,store,manager}.rs`, and `http/{headers,client}.rs`**
  - `FileCipherSessionStore`: format `[12-byte random nonce][AES-256-GCM ciphertext + 16-byte tag]`; atomic write via `<file>.tmp.<rand>` + `sync_all` + `rename`; on decryption failure return `StoreError::DecryptionFailed` without modifying the file.
  - `BiliHttpClient`: disables `reqwest` internal cookie store so cookies are strictly injected per-request from the frozen `AccountCookieSession` (or explicit one-shot `CookieMap`), and response `Set-Cookie` headers are parsed and routed strictly back to `frozen.storage_key`.
  - Auto-bind stable `buvid3 = format!("{}infoc", Uuid::new_v4().to_string().to_uppercase())` whenever a session has no `buvid3`.
  - `is_bilibili_domain` matches exact or subdomain of `bilibili.com`, `bilibili.tv`, `biliapi.net`, `biliapi.com`, `hdslb.com`, `bilivideo.com`, `bilivideo.cn`.

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions): `cargo test -p bili-core --test session_isolation_tests`
  - Expected: All 5 isolation/encryption/routing tests PASS.

- [ ] **Step 4: Commit**
  - `git add crates/bili-core/Cargo.toml crates/bili-core/src/lib.rs crates/bili-core/src/error.rs crates/bili-core/src/session crates/bili-core/src/http crates/bili-core/tests/session_isolation_tests.rs && git commit -m "feat(bili-core): add SessionStore, AES-GCM vault, multi-account isolation, and HTTP header policy"`

---

### Task 8: `crates/bili-core` Signing Layer (`AppSign` + `WBI` Dual-Channel Key Manager)

**Files:**
- Create: `crates/bili-core/src/auth/mod.rs`
- Create: `crates/bili-core/src/auth/app_sign.rs` (citing `jay3-yy/BiliPai` `AppSignUtils.kt`)
- Create: `crates/bili-core/src/auth/wbi.rs` (citing `jay3-yy/BiliPai` `WbiUtils.kt` & `WbiKeyManager.kt`)
- Modify: `crates/bili-core/src/lib.rs` (expose `pub mod auth;`)
- Create: `crates/bili-core/tests/signing_tests.rs`

**Interfaces:**
- Consumes: `AccessTokenPlatform`, `PersistedWbiKeys`, `SessionStore`, `CoreError` from Task 7.
- Produces:
  - `AppCredential { pub appkey: &'static str, pub appsec: &'static str }` constants: `ANDROID_HD` (`dfca71928277209b` / `b5475a8825547a4fc26c7d518eaaa02e`), `TV` (`4409e2ce8ffd12b8` / `59b43e04ad6965f34319062b478f83dd`), `ANDROID` (`1d8b6e7d45233436` / `560c52ccd288fed045859ed18bffd973`), `ANDROID64` (`783bbb7264451d82` / `2653583c8873dea268ab9386918b1d65`)
  - `sign_encoded(params: BTreeMap<String, String>, cred: AppCredential) -> BTreeMap<String, String>`
  - `sign_raw(params: BTreeMap<String, String>, cred: AppCredential) -> BTreeMap<String, String>`
  - `WbiSignOptions { pub include_dm_img: bool }` (default `false`)
  - `wbi_sign(params: BTreeMap<String, String>, keys: &PersistedWbiKeys, wts_sec: u64, opts: WbiSignOptions) -> BTreeMap<String, String>`
  - `gen_web_ticket_hexsign(ts_sec: u64) -> String` (HMAC-SHA256 key `"XgwsnGZ1p"`, data `"ts{ts_sec}"`)
  - `WbiKeyManager::new(api_base: String, client: reqwest::Client, store: Arc<dyn SessionStore>) -> Self`
  - `WbiKeyManager::get_keys(&self, csrf: Option<&str>, force_refresh: bool) -> Result<PersistedWbiKeys, CoreError>`
  - `WbiKeyManager::invalidate(&self)`

- [ ] **Step 1: Write failing signing & WBI tests in `crates/bili-core/tests/signing_tests.rs`**
  - Pin exact assertions:
    - `app_sign_encoded_uses_percent20_and_sorted_keys`: verify `ANDROID_HD` `sign_encoded` encodes `"hello world!"` with `%20` (not `+`), sorts keys alphabetically, appends `appkey=dfca71928277209b`, and computes exact MD5 with `b5475a8825547a4fc26c7d518eaaa02e`.
    - `wbi_mixin_key_and_sign_filters_special_chars_and_omits_dm_img_by_default`: known `img_key` + `sub_key` -> exact 32-char `mixin_key` via `MIXIN_KEY_ENC_TAB`, strips `[!'()*]` from param values, encodes spaces as `%20`, keeps `~` unencoded, produces exact `w_rid`, and asserts `dm_img_list`/`dm_img_str` are ABSENT when `WbiSignOptions::default()`.
    - `wbi_sign_includes_dm_img_when_opted_in`: `WbiSignOptions { include_dm_img: true }` adds `dm_img_list`, `dm_img_str`, `dm_cover_img_str`, `dm_img_inter` before signing.
    - `wbi_manager_prefers_gen_web_ticket_persists_to_store_and_deduplicates_concurrent_refresh`: `wiremock` serves `POST /bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket` verifying `key_id=ec02`, `hexsign`, `context[ts]`; spawn 8 concurrent `get_keys()` tasks -> mock receives exactly `1` HTTP call and `store.load_wbi_cache()` returns the persisted keys.
    - `wbi_manager_falls_back_to_nav_with_24h_ttl_when_ticket_fails`: `GenWebTicket` returns 500 -> falls back to `GET /x/web-interface/nav`, extracts `wbi_img` keys with `24h` TTL; `invalidate()` forces refresh on next call.

- [ ] **Step 2: Implement `auth/mod.rs`, `auth/app_sign.rs`, and `auth/wbi.rs`**
  - Exact `MIXIN_KEY_ENC_TAB` from spec section 4.3.
  - `WbiKeyManager` hydrates initial keys from `store.load_wbi_cache()`, guards refresh via `tokio::sync::Mutex<Option<PersistedWbiKeys>>`, persists refreshed keys via `store.save_wbi_cache(...)`, treats keys within `30 min` (`1_800_000 ms`) of `expires_at_ms` as expired, and triggers prefresh when `< 1 hour` (`3_600_000 ms`) remains.
  - Extract key stem from URL: substring after last `'/'` and before first `'.'`.

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions): `cargo test -p bili-core --test signing_tests`
  - Expected: All 5 signing/WBI tests PASS.

- [ ] **Step 4: Commit**
  - `git add crates/bili-core/src/lib.rs crates/bili-core/src/auth/mod.rs crates/bili-core/src/auth/app_sign.rs crates/bili-core/src/auth/wbi.rs crates/bili-core/tests/signing_tests.rs && git commit -m "feat(bili-core): add AppSign and dual-channel WBI key manager"`

---

### Task 9: `crates/bili-core` Auth Flows (TV-HD QR, Web QR Fallback, Cookie Import, TV Token Refresh & Post-Login Sync)

**Files:**
- Create: `crates/bili-core/src/auth/cookie_import.rs` (citing `jay3-yy/BiliPai` `LoginCookieImportPolicy.kt`)
- Create: `crates/bili-core/src/auth/login.rs` (citing `jay3-yy/BiliPai` `SessionRepository.kt`, `LoginViewModel.kt`, `TokenRefreshHelper.kt`)
- Modify: `crates/bili-core/src/auth/mod.rs` (re-export `cookie_import` & `login`)
- Create: `crates/bili-core/tests/auth_flows_tests.rs`

**Interfaces:**
- Consumes: `SessionManager`, `BiliHttpClient`, `AccountSessionIdentity` (Task 7); `AppCredential`, `sign_encoded`, `sign_raw` (Task 8).
- Produces:
  - `parse_login_cookie_header(raw: &str) -> Result<CookieMap, CoreError>`
  - `QrCodeChallenge { pub url: String, pub token: String }` (`auth_code` for TV-HD, `qrcode_key` for Web)
  - `QrPollState { Waiting, ScannedUnconfirmed, Expired, Confirmed(AccountCookieSession) }`
  - `AuthService::new(passport_base: String, api_base: String, http: Arc<BiliHttpClient>, sessions: Arc<SessionManager>)`
  - `request_tv_qr(&self) -> Result<QrCodeChallenge, CoreError>`
  - `poll_tv_qr(&self, auth_code: &str) -> Result<QrPollState, CoreError>`
  - `request_web_qr(&self) -> Result<QrCodeChallenge, CoreError>`
  - `poll_web_qr(&self, qrcode_key: &str) -> Result<QrPollState, CoreError>`
  - `import_cookie(&self, raw_cookie: &str) -> Result<AccountCookieSession, CoreError>`
  - `refresh_tv_token(&self) -> Result<bool, CoreError>`
  - `sync_current_account_session(&self, expected: AccountSessionIdentity) -> Result<Option<AccountCookieSession>, CoreError>`

- [ ] **Step 1: Write failing auth flow tests in `crates/bili-core/tests/auth_flows_tests.rs`**
  - Pin `wiremock` tests (including Review Focus #2):
    - `tv_hd_qr_request_and_poll_status_transitions`: verify `POST /x/passport-tv-login/qrcode/auth_code` sends `ANDROID_HD` signed **Query** params (`local_id=0`, `platform=android`, `mobi_app=android_hd`, `appkey=dfca71928277209b`, `ts`, `sign`); verify `/x/passport-tv-login/qrcode/poll` maps `86039 -> Waiting`, `86090 -> ScannedUnconfirmed`, `86038 -> Expired`, and `0 -> Confirmed` saving `access_token_platform = Some(AccessTokenPlatform::AndroidHd)`, `SESSDATA`, `bili_jct`, and synced nav profile.
    - `web_qr_fallback_extracts_set_cookie_headers`: verify `GET /x/passport-login/web/qrcode/generate` and `/poll` map `86101`/`86090`/`86038`/`0` and extract `SESSDATA` + `bili_jct` from HTTP `Set-Cookie` headers on `code == 0`.
    - `cookie_import_strips_prefixes_rejects_injection_and_isolates_failed_nav` (Review Focus #2):
      - Accepts multi-line `Cookie: SESSDATA="abc123"; bili_jct=xyz` and `Set-Cookie: DedeUserID=99`.
      - Rejects missing `SESSDATA`, empty `SESSDATA`, values containing `\r`, `\n`, `;`, `"`, `\`, or non-ASCII bytes.
      - When Account A (`mid=1001`) is active and `import_cookie("SESSDATA=expired")` hits `/x/web-interface/nav` returning `{ code: 0, data: { isLogin: false } }`, returns `Err(CoreError::InvalidSession)` and Account A remains active with untouched cookies.
    - `tv_token_refresh_only_runs_for_tv_platform_and_aborts_if_switched`: session with `access_token_platform = AndroidHd` returns `Ok(false)` with 0 HTTP calls; session with `Tv` posts `TV` signed FormBody to `/x/passport-tv-login/h5/refresh`; if active account switches mid-flight, stale refresh response does NOT overwrite the newly active account.
    - `sync_current_account_session_drops_result_on_generation_mismatch`: if active account switches before `/x/web-interface/nav` completes, `sync_current_account_session(old_identity)` returns `Ok(None)` without mutating the vault.

- [ ] **Step 2: Implement `auth/cookie_import.rs` and `auth/login.rs`**
  - `parse_login_cookie_header`: split lines -> strip case-insensitive leading `Cookie:` or `Set-Cookie:` -> split by `;` -> split first `=` -> trim whitespace and matching outer `"` -> validate `SESSDATA` non-empty and every value byte is in `0x21..=0x7E` excluding `;`, `"`, `\`.
  - `import_cookie`: executes `GET /x/web-interface/nav` via `http.execute_with_explicit_cookie(...)` (never touches `SessionManager` before verifying `code == 0 && data.isLogin && data.mid > 0`).
  - `refresh_tv_token`: guarded by single-flight `tokio::sync::Mutex<()>` inside `AuthService`, checks `access_token_platform == Some(AccessTokenPlatform::Tv)` and non-empty `refresh_token`, compares pre/post `(mid, storage_key)` before committing updated tokens & cookies.

- [ ] **Step 3: CI verification command**
  - Run (in GitHub Actions): `cargo test -p bili-core` and `cargo clippy --workspace --exclude lan-app --all-targets -- -D warnings`.
  - Expected: All `bili-core` tests PASS with zero clippy warnings.

- [ ] **Step 4: Commit**
  - `git add crates/bili-core/src/auth crates/bili-core/tests/auth_flows_tests.rs && git commit -m "feat(bili-core): implement TV-HD QR, Web QR, Cookie import, and TV token refresh"`

---

### Task 10: Minimal `crates/lan-app` Makepad 2.0 Mobile Smoke Shell & End-to-End CI Gate

**Files:**
- Create: `crates/lan-app/Cargo.toml`
- Create: `crates/lan-app/ios/Info.plist`
- Create: `crates/lan-app/resources/android/res/xml/network_security_config.xml`
- Create: `crates/lan-app/resources/android/AndroidManifest.xml.template`
- Create: `crates/lan-app/src/main.rs`

**Interfaces:**
- Consumes: `makepad-widgets` (`rev = 15cf31c3a0f67f762acf7c382b8322554b6415d3`, `default-features = false`), `lan-zig-ffi`, `bili-core`.
- Produces: Bootable mobile smoke binary for Android (`aarch64-linux-android` APK) and iOS (`aarch64-apple-ios-sim` `.app` + `aarch64-apple-ios` unsigned `.ipa`), proving `libzig_core.a` + `bili-core` + `makepad-widgets` link cleanly on both mobile platforms.

- [ ] **Step 1: Create `crates/lan-app/Cargo.toml` and mobile manifest/plist configs**
  - `crates/lan-app/Cargo.toml`:
    - `[package]` `name = "lan-app"`, `version.workspace = true`, `edition.workspace = true`, `license.workspace = true`.
    - `[package.metadata.packager]` `identifier = "io.github.lan.mobile"`, `product_name = "岚"`.
    - `[package.metadata.makepad.android]` `min_sdk_version = 26`, `version_code = 1`.
    - `[package.metadata.makepad.ios]` `info_plist = "ios/Info.plist"`.
    - `[dependencies]`: `makepad-widgets.workspace = true`, `bili-core = { path = "../bili-core" }`, `lan-zig-ffi = { path = "../lan-zig-ffi" }`.
  - `crates/lan-app/ios/Info.plist`: partial plist dictionary containing `CFBundleDisplayName = "岚"`, `UIBackgroundModes = ["audio"]`, `NSFaceIDUsageDescription = "用于解锁「岚」隐私锁"`, and `NSAppTransportSecurity` with `NSAllowsArbitraryLoads = false` and `NSExceptionDomains` strictly limited to `127.0.0.1` and `localhost` (`NSExceptionAllowsInsecureHTTPLoads = true`).
  - `crates/lan-app/resources/android/res/xml/network_security_config.xml`: `<base-config cleartextTrafficPermitted="false"/>` + `<domain-config cleartextTrafficPermitted="true"><domain includeSubdomains="false">127.0.0.1</domain><domain includeSubdomains="false">localhost</domain></domain-config>`.
  - `crates/lan-app/resources/android/AndroidManifest.xml.template`: clean Android 8.0–15 (`{min_sdk_version}` / `{target_sdk_version}`) manifest matching Makepad's activity contract (`MakepadActivity` / `singleTask` / `adjustNothing|stateUnchanged` / `enableOnBackInvokedCallback="true"`), binding `android:networkSecurityConfig="@xml/network_security_config"`, and requesting only mobile client permissions (`INTERNET`, `ACCESS_NETWORK_STATE`, `WAKE_LOCK`, `USE_BIOMETRIC`).

- [ ] **Step 2: Create minimal `crates/lan-app/src/main.rs` following Makepad 2.0 `15cf31c3` contract**
  - Uses `app_main!(App, font_set: System);` directly in `src/main.rs` (no `src/lib.rs`, matching upstream `apps/calculator/src/main.rs` so Android `generate_android_wrapper_manifest` exports `JNI_OnLoad` and iOS runs `UIApplicationMain` on the main thread).
  - Implements `AppMain::script_mod(vm: &mut ScriptVm) -> ScriptValue` calling `makepad_widgets::script_mod(vm); self::script_mod(vm)`.
  - Renders an Optical Darkroom smoke canvas (`#0D1014` background, `width: Fill`, `height: Fill`, `new_batch: true`, Cerulean Beam `#x00A8E8` accent label displaying `岚`, `option_env!("LAN_REPO_URL")`, and on `handle_startup` instantiates `lan_zig_ffi::DanmakuEngine::new()` and `bili_core::auth::app_sign::AppCredential::ANDROID_HD` to guarantee mobile linker keeps both crates wired end-to-end).

- [ ] **Step 3: Commit**
  - `git add crates/lan-app && git commit -m "feat(lan-app): add Makepad 2.0 mobile smoke shell and iOS/Android manifests"`

- [ ] **Step 4: Run full Phase 1 CI Verification Gate (NO local compilation)**
  - Push branch to GitHub remote and monitor `.github/workflows/ci.yml`:
    - `git push -u origin HEAD`
    - `gh run watch --exit-status`
  - Expected: ALL 4 CI jobs PASS:
    1. `zig-and-rust-tests`: `zig build test` green, `cargo test --workspace --exclude lan-app` green, `cargo clippy` zero warnings.
    2. `zig-mobile-cross-check`: `aarch64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` `libzig_core.a` built with zero external dynamic deps.
    3. `build-android-apk`: Android ARM64 `.apk` built & uploaded.
    4. `build-ios-ipa`: iOS simulator `.app` + `aarch64-apple-ios` unsigned `.ipa` built & uploaded.
  - Note: If no GitHub remote is configured yet, stop and report all files committed and ready for remote push without claiming CI pass.

---

## Subsequent Phases (Deferred to Dedicated Plans After Phase 1 CI Green)

Per `writing-plans` scope discipline, separate implementation plans will be authored once Phase 1's verified CI baseline is locked in:
- **Phase 2 Plan** (`docs/superpowers/plans/<date>-phase2-mobile-ui-theme-login-home.md`): `mod.themes.lan_dark` / `lan_light`, safe-area mobile shell, 4-tab navigation, About page (`LAN_REPO_URL` + GPL-3.0 + BiliPai attribution), GPU QR Matrix Login + Cookie import UI, `PortalList` Home Feed (single-col YT cinema <-> dual-col Bilibili grid toggle + pull-to-refresh + image LRU cache) & basic search.
- **Phase 3 Plan** (`docs/superpowers/plans/<date>-phase3-player-proxy-danmaku-comments.md`): `bili-core` DASH/durl playurl + token-authenticated `127.0.0.1` Loopback proxy + `zig-core` ring buffer + `PlaybackBackend` (`NativeVideoBackend`: iOS fMP4-HLS 4K/HDR & Android `durl` 1080P), sticky 16:9 / fullscreen / mini-player, single-finger brightness/volume/seek/long-press-speed gestures, 120fps Zig GPU danmaku + `.webmask`/`.mobmask` shader compositing, video detail & bottom-drawer nested comments with virtual keyboard avoidance.
- **Phase 4 Plan** (`docs/superpowers/plans/<date>-phase4-ndk-dash-parity-os-release.md`): `AndroidNdkDashBackend` (`AMediaExtractor + AMediaCodec -> OesDecodeSurface + AAudio`), full BiliPai parity (Dynamic, Live HLS + Zig WS danmaku, Bangumi PGC, Story, Space, History/Fav/WatchLater/foreground offline DASH cache, Messages, multi-account purpose UI, SMS/Password login), native background audio lock-screen controls, native biometric privacy lock, mobile app icons & `.github/workflows/release.yml`.
