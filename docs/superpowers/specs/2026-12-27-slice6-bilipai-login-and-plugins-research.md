# Slice 6 Research: BiliPai Login Parity and Plugin Compatibility

> Status: Research and architecture findings, dated 2026-12-27.
> Author: Research Worker for project Lan.
> Scope: (1) exact `jay3-yy/BiliPai` login flows and the delta against our local `crates/bili-core/src/auth/`; (2) exact `jay3-yy/BiliPai` plugin runtime format and a concrete Slice 6 design for Lan (Rust + Makepad 2.0 + Zig on iOS + Android).
> Frozen source of truth for BiliPai: repository `jay3-yy/BiliPai`, branch `main`, commit `0343aa5041362953f77d499b42593b95996095f8` (committed 2026-12-26T15:53:25Z, message "chore(build,release): 升级 R8 至 9.6.3 修复 Release VerifyError 并递增版本码至 700").
> Repository facts (verified via GitHub REST API): `full_name` jay3-yy/BiliPai, `default_branch` main, `license` GPL-3.0, language Kotlin, `pushed_at` 2026-12-26T16:11:46Z, Android `versionCode = 700`, `versionName = "0.15.5"`, `minSdk = 26`, `targetSdk = 37` (API 37.2), `compileSdk 37.2`, JVM toolchain 21.

---

## 0. Executive Summary (verified findings only)

### 0.1 BiliPai login methods (every method the app exposes)

`LoginMethod` enum in `app/src/main/java/com/android/purebilibili/feature/login/LoginScreen.kt` (lines 94-102) defines exactly six user-facing login methods:

1. `TV_QR` — default and recommended. It is actually the **Android-HD QR** flow: request via `QrLoginRepository.generate()` → `PassportApi.generateHdQrCode` (`POST https://passport.bilibili.com/x/passport-tv-login/qrcode/auth_code`) signed with the **android_hd** appkey. Polling `pollHdQrCode` (`POST .../qrcode/poll`) returns an `access_token` with `TokenManager.ACCESS_TOKEN_PLATFORM_ANDROID_HD`, unlocking 4K/HDR/1080P60. Poll codes: `0` success, `86039` not yet confirmed, `86090` scanned not confirmed, `86038` expired.
2. `OFFICIAL_TV_SCAN` — authorizes **another** device. This device already holds a logged-in session and scans/confirms the other device's QR via `OfficialQrAuthorizationService` using `access_key` plus app signing (web path signs with android64, TV path with TV key). Not a login for this device.
3. `PASSWORD` — phone/username + password, RSA-encrypted, App endpoint `POST x/passport-login/oauth2/login`. On `code=0` with `data.status=2` it enters a safe-center risk challenge (SMS verify) before tokens are issued.
4. `SMS` — phone + country cid + Geetest captcha. Send `POST x/passport-login/sms/send`, login `POST x/passport-login/login/sms`. Captcha is Geetest via `GET x/passport-login/captcha?source=main_web`; `-105` means re-challenge.
5. `COOKIE_IMPORT` — paste a raw `Cookie:` header; validated against `GET https://api.bilibili.com/x/web-interface/nav`.
6. `BILIPAI_TRANSFER` — device-to-device session transfer via encrypted QR (session plus optional settings/plugin content). Controlled by `ENABLE_BILIPAI_TRANSFER = true`.

Plus non-login-related but required behaviors: multi-account isolation (`AccountSessionStore`, `AccountCookieSession`, `TokenManager`), account switch (`syncCurrentAccountSession`, "登录期间账号已切换" guard), logout (`SessionRepository.signOut`), and TV token refresh (`TokenRefreshHelper`).

### 0.2 BiliPai plugin system (exact runtime format)

BiliPai has **three distinct plugin layers** that must not be conflated:

1. **Compile-time Kotlin SDK** (`plugin-sdk/`, Maven artifact `com.github.jay3-yy.BiliPai:plugin-sdk:0.1.0-SNAPSHOT`, namespace `com.android.purebilibili.plugin.sdk`). Defines Kotlin interfaces `Plugin`, `PluginCapabilityManifest`, `FeedPlugin`, `PlayerPluginApi`, `DanmakuPluginApi`, `PlaybackCdnPlugin`, `RecommendationPluginApi`, `VideoEnhancementPluginApi`, `EyeProtectionPluginApi`, `CastPluginApi`. These are linked at build time; they are **not** loadable at runtime and are not cross-platform-consumable.
2. **BPX runtime** (the real "plugin market"): sandboxed JavaScript and declarative JSON, executed by **QuickJS** via `com.dokar.quickjs`. Two on-disk formats:
   - `.bpx.js` (`format = "js"`, `bpxVersion: 2`) — a script that sets `globalThis.BPX = { manifest, handlers }`; the host evaluates handler functions in a QuickJS sandbox and validates their structured output.
   - `.bpx.json` (`format = "json"`, `bpxVersion: 1` or `2`) — purely declarative packages: feed rule packs (`rules`), theme skins (`skin`), and comment composer keyboards (`composer`). No JS executes.
3. **Android-only host features** implemented as Kotlin "built-in plugins" (Cast, DLNA, Gamepad, EyeProtection, Anime4K/VideoEnhancement, WebView sandbox). These are compiled into the app and are not installable/fetchable.

BPX lifecycle, permissions, storage, registry signing, and sandbox limits are all verified (see Section 2).

### 0.3 Slice 6 strategy (headline)

- **BPX v1 declarative packages** (feed rule packs, skins, composer) are 100% portable to pure Rust on iOS + Android with no JS engine. This is the highest-confidence cross-platform tier.
- **BPX v2 JS packages** are also portable if Lan embeds QuickJS in Rust (for example `rquickjs`) and reimplements the four bridge surfaces (`http` → reqwest + SSRF guard; `html` → html5ever/scraper; `crypto` → md5/sha2/hmac/base64; `storage` → per-account directory). QuickJS is a pure interpreter, so no JIT is required and iOS is viable.
- **Android-only features** (Cast, DLNA, Gamepad, EyeProtection, Anime4K GPU shaders) are **not** delivered as installable BPX in Lan; they remain native Rust/Makepad host capabilities or are out of scope.
- **`theme.skin` is only partially compatible** because Lan is dark-only pure `#000000`; only dark tokens and `seekbarAccent` map to Lan tokens, light and liquidGlass tokens are ignored.
- Recommended host: a new workspace crate `crates/lan-plugin-host` (Rust, optional module inside workspace), with `bili-core` reused for HTTP/session/settings. Zig stays responsible for danmaku/mask/live codecs; it is not needed for the plugin host.

---

## 1. BiliPai Exact Login Flows

### 1.1 Verified source inventory

All paths below were fetched from `raw.githubusercontent.com/jay3-yy/BiliPai/main/...` at commit `0343aa5`.

| Concern | File |
|---|---|
| Method enum and screen wiring | `app/src/main/java/com/android/purebilibili/feature/login/LoginScreen.kt` |
| State machine and all login logic | `app/src/main/java/com/android/purebilibili/feature/login/LoginViewModel.kt` |
| QR model and URL parser | `app/src/main/java/com/android/purebilibili/feature/login/BilibiliLoginQr.kt` |
| Cookie import policy | `app/src/main/java/com/android/purebilibili/feature/login/LoginCookieImportPolicy.kt` |
| App SMS/password param builders | `app/src/main/java/com/android/purebilibili/feature/login/LoginAppAuthPolicy.kt` |
| Phone region model and cid/dialing split | `app/src/main/java/com/android/purebilibili/feature/login/LoginPhonePolicy.kt` |
| Password risk (safe center) policy | `app/src/main/java/com/android/purebilibili/feature/login/LoginRiskPolicy.kt` |
| Geetest captcha retry parse | `app/src/main/java/com/android/purebilibili/feature/login/LoginCaptchaRetryPolicy.kt` |
| Official TV-scan authorization | `app/src/main/java/com/android/purebilibili/feature/login/OfficialQrAuthorizationService.kt` |
| TV confirmation cookie | `app/src/main/java/com/android/purebilibili/feature/login/TvQrConfirmationPolicy.kt` |
| WebView style injection only | `app/src/main/java/com/android/purebilibili/feature/login/LoginUtils.kt` |
| Session persistence | `core-data/.../data/repository/SessionRepository.kt` |
| Passport API endpoints | `core-data/.../core/network/ApiClient.kt` (interface `PassportApi`, lines 2805-3013) |
| App signing and appkeys | `core-data/.../core/network/AppSignUtils.kt` |
| Response models | `core-data/.../data/model/response/LoginModels.kt` |

### 1.2 Method-by-method detail

#### 1.2.1 TV QR (Android-HD high quality) — `TV_QR`
- Request: `LoginViewModel.loadTvQrCode()` → `QrLoginRepository.generate()` → `buildHdQrLoginParams(authCode = null)` builds `{ local_id: "0", ts, platform: "android", mobi_app: "android_hd" }` then `AppSignUtils.signForAndroidHdLogin` (appkey `dfca71928277209b`, appsec `b5475a8825547a4fc26c7d518eaaa02e`), posts to `x/passport-tv-login/qrcode/auth_code`.
- Response provides `data.url` (QR content) and `data.auth_code`. The QR image is drawn locally with ZXing `QRCodeWriter` (`LoginViewModel.generateQrBitmap`, 512x512, RGB_565).
- Poll: `buildHdQrLoginParams(authCode)` posts `{ auth_code, local_id: "0", ts }` to `x/passport-tv-login/qrcode/poll` (same android_hd signature). On `code = 0`, cookies come from `data.cookie_info.cookies`; `access_token` and `refresh_token` come from `data` (`TvPollData`), `mid` from `data.mid`. `completeLogin(..., accessTokenPlatform = TokenManager.ACCESS_TOKEN_PLATFORM_ANDROID_HD)`.
- Poll interval: `delay(2000)` in `startTvPolling`.

#### 1.2.2 Web QR (fallback) — `loadWebQrCode()` (not a tab; kept as backup)
- Generate: `PassportApi.generateQrCode` → `GET x/passport-login/web/qrcode/generate`, returns `data.url` and `data.qrcode_key`.
- Poll: `GET x/passport-login/web/qrcode/poll?qrcode_key=...`, reads `data.code` (`86101` waiting, `86090` scanned, `86038` expired, `0` success) and extracts `SESSDATA` and `bili_jct` from `Set-Cookie`. On success `completeLogin(source = "qrcode_web")` with no access token.

#### 1.2.3 SMS + Geetest captcha — `SMS`
- Country list: `GET web/generic/country/list` (`getCountryList`). Note the model split: passport country `id` is the SMS `cid`; `country_id` is the dialing code. China `cid = 1`, dialing `86`.
- Captcha: `GET x/passport-login/captcha?source=main_web` returns Geetest `gt`/`challenge`/`token` (`CaptchaManager`, `GeetestConfigPolicy`).
- Send SMS: `LoginViewModel.sendSmsCode` builds `buildAndroidSmsSendParams` (appkey android_hd base params plus `cid`, `tel`, `login_session_id`, `buvid`, optional `recaptcha_token`/`gee_challenge`/`gee_validate`/`gee_seccode`) then `signForAndroidHdLogin`, posts `POST x/passport-login/sms/send`.
- Login: `loginBySms(code)` fetches RSA public key via `GET x/passport-login/web/key`, encrypts a random 16-char device token with `RsaEncryption.encrypt`, builds `buildAndroidSmsLoginParams` (`cid`, `tel`, `code`, `captcha_key`, device params `bili_local_id/buvid/device/device_id/device_name/dt/local_id`, `from_pv`, `from_url`), posts `POST x/passport-login/login/sms`.
- `-105` triggers a fresh Geetest challenge parsed from the returned `recaptcha_url`; a fallback Geetest is fetched from `POST x/safecenter/captcha/pre` when the response asks for captcha without a usable URL (`prepareFallbackSmsCaptcha`).

#### 1.2.4 Password + safe-center risk — `PASSWORD`
- `loginByPassword(phone, password)`: `GET x/passport-login/web/key` for RSA public key + `hash`, `RsaEncryption.encryptPassword(password, key, hash)`, encrypt device token, build `buildAndroidPasswordLoginParams` (adds `username`, `password`, `permission: "ALL"`, `from_pv: "main.homepage.avatar-nologin.all.click"`, `from_url`), `signForAndroidHdLogin`, posts `POST x/passport-login/oauth2/login`.
- If `code = 0` but `data.status = 2` and `data.url` present (`isPasswordLoginRiskChallenge`), it enters safe-center verification: `parseRiskVerifyUrl` extracts `tmp_token`, `request_id`, `source`; `GET x/safecenter/user/info`; `POST x/safecenter/captcha/pre`; `POST x/safecenter/common/sms/send`; `POST x/safecenter/login/tel/verify`; then `POST x/passport-login/oauth2/access_token` to exchange the authorization code for tokens.

#### 1.2.5 Cookie import — `COOKIE_IMPORT`
- `LoginCookieImportPolicy.parseLoginCookieHeader` normalises `Cookie:` / `Set-Cookie:` prefixes, splits on `;`, strips quoted values, requires non-blank `SESSDATA`, and exposes `csrf` (`bili_jct`), `buvid3`, `dedeUserId`.
- `LoginViewModel.loginByCookie` validates via `validateCookieSession` (`GET https://api.bilibili.com/x/web-interface/nav` with forced cookie header), requires `data.isLogin` and `data.mid > 0`, then `completeLogin(source = "cookie_import")`.

#### 1.2.6 Official TV scan (authorize another device) — `OFFICIAL_TV_SCAN`
- `OfficialQrAuthorizationService.prepare(qr)`: builds a confirmation cookie with `buildTvQrConfirmationCookie` (SESSDATA, bili_jct, DedeUserID, buvid3), validates it, checks account identity match, requires a non-blank `access_key`, and for WEB QR performs `GET x/passport-login/web/qrcode/check` and `GET .../scene` (android64 headers + sign).
- `confirm(prepared)`: for WEB calls `POST x/passport-login/web/qrcode/confirm` (signing empty values as `key=`), for TV calls `POST x/passport-tv-login/h5/qrcode/confirm` with `scanning_type = 1`. Signing uses `signForTvApi` when the token platform is TV, else `signForAndroidHdLogin`. This path only authorizes the other device; credentials are delivered to that device's poll.

#### 1.2.7 Device-to-device transfer — `BILIPAI_TRANSFER`
- Implemented under `feature/login/BiliPaiTransfer*` (chunks, content, crypto, keystore, scanner, session). It is an encrypted QR transfer of session plus optional settings/plugin content, gated by `ENABLE_BILIPAI_TRANSFER = true`. After import it calls `completeTransferredLogin()` → `finishLogin("bilipai_transfer")`. The crypto/keystore uses Android Keystore (`BiliPaiTransferKeyStore`).

#### 1.2.8 Multi-account, switch, logout, refresh
- Persistence: `SessionRepository.save` seeds `AccountCookieStore`, `TokenManager.applyStoredSession` (with `forceEvictHttpCache = true`), and `AccountSessionStore.upsertCurrentAccount`.
- Switch guard: `syncCurrentAccountSession` re-reads nav and rejects if `TokenManager.accountIdentity` changed mid-flight ("登录期间账号已切换").
- Logout: `SessionRepository.signOut` clears `TokenManager`, active account, and playback account mid.
- Refresh: `TokenRefreshHelper` refreshes TV tokens via `x/passport-tv-login/h5/refresh` and rotates cookies.

### 1.3 Endpoint summary (verified from `PassportApi`)

| Purpose | Method + path |
|---|---|
| Nav / session validation | `GET https://api.bilibili.com/x/web-interface/nav` |
| Web QR generate / poll / check / scene / confirm | `x/passport-login/web/qrcode/{generate,poll,check,scene,confirm}` |
| Country list | `GET web/generic/country/list` |
| Geetest captcha | `GET x/passport-login/captcha?source=main_web` |
| SMS send (web / app) | `POST x/passport-login/web/sms/send` ; `POST x/passport-login/sms/send` |
| SMS login (web / app) | `POST x/passport-login/web/login/sms` ; `POST x/passport-login/login/sms` |
| RSA web key | `GET x/passport-login/web/key` |
| Password (web / app) | `POST x/passport-login/web/login` ; `POST x/passport-login/oauth2/login` |
| Safe center | `x/safecenter/user/info`, `x/safecenter/captcha/pre`, `x/safecenter/common/sms/send`, `x/safecenter/login/tel/verify` |
| OAuth2 token exchange | `POST x/passport-login/oauth2/access_token` |
| HD/TV QR auth_code / poll | `POST x/passport-tv-login/qrcode/auth_code` ; `POST x/passport-tv-login/qrcode/poll` |
| TV confirm / refresh | `POST x/passport-tv-login/h5/qrcode/confirm` ; `POST x/passport-tv-login/h5/refresh` |

### 1.4 Baseline: our local `crates/bili-core/src/auth/`

Verified local files (read in full): `app_sign.rs`, `cookie_import.rs`, `login.rs`, `qr_matrix.rs`, `wbi.rs`, `mod.rs`; plus `session/{types,manager,store}.rs`.

What Lan already implements:
- `app_sign.rs`: `AppCredential::{ANDROID_HD, TV, ANDROID, ANDROID64}` with the exact same keys as BiliPai `AppSignUtils`; `sign_encoded` (percent-encoded key/value + appsec, MD5) and `sign_raw`.
- `cookie_import.rs`: strict RFC-style cookie parser (`parse_login_cookie_header`) requiring `SESSDATA`; rejects CR/LF and invalid names/values.
- `login.rs` (`AuthService`): `request_tv_qr` / `poll_tv_qr` (classic TV QR via `x/passport-tv-login/qrcode/auth_code` and `/poll`, signed with `AppCredential::TV` — appkey `4409e2ce8ffd12b8`); `request_web_qr` / `poll_web_qr`; `import_cookie`; `refresh_tv_token`; `sync_current_account_session`; nav profile fetch. Poll states: `Waiting`, `ScannedUnconfirmed`, `Expired`, `Confirmed(AccountCookieSession)`.
- `qr_matrix.rs`: pure-Rust ISO/IEC 18004 QR encoder (versions 1-10, EC L/M), so Lan renders QR natively with no WebView.
- `session/`: `AccountCookieSession` (storage key `SHA-256(SESSDATA)`), `AccountPurpose::{Main,Recommendation,WatchHistory,Playback}`, `generation` guard (`AccountSessionIdentity{mid,generation}`), `SessionVault` with `AES-256-GCM` `FileCipherSessionStore`, `buvid3_bindings`, purpose routing. `AuthService` uses `upsert_and_activate` / `update_session_if_current` / `is_current_identity` for the generation guard.

### 1.5 Exact delta to reach BiliPai-equivalent login WITHOUT WebView

| # | Capability | BiliPai mechanism | Local state | Delta needed in Lan |
|---|---|---|---|---|
| D1 | High-quality QR token platform | Android-HD-signed QR (`signForAndroidHdLogin`, appkey `dfca71928277209b`) on `x/passport-tv-login/qrcode/*`, `accessTokenPlatform = ANDROID_HD` | `login.rs` uses `AppCredential::TV` on the same endpoints → TV token | Add an Android-HD-signed `request_tv_qr` / `poll_tv_qr` variant (or switch the TV flow to `ANDROID_HD`) and set `access_token_platform = Some(AndroidHd)`; keep classic TV as a fallback. Pure logic change, no new deps. |
| D2 | Web QR fallback | `x/passport-login/web/qrcode/*` | Implemented (`request_web_qr` / `poll_web_qr`) | None; already present. |
| D3 | Cookie import | `LoginCookieImportPolicy` | Implemented (`import_cookie` + `parse_login_cookie_header`) | None; already present. |
| D4 | Phone region list | `GET web/generic/country/list` with cid vs dialing split | Absent | Add `auth/phone_region.rs`: `PhoneRegion{cid, dialing_code, name, min/max digits, is_common}` mirroring `LoginPhonePolicy`, plus `resolveSmsApiCid` (`country_id`) and digit-range validation. |
| D5 | Geetest captcha | `x/passport-login/captcha?source=main_web`, `-105` re-challenge, safe-center fallback | Absent | Add captcha fetch + challenge parse (`parse_login_recaptcha_url`) and a Geetest token carrier struct; requires a solver surface (Lan UI renders Geetest, or accept `validate/seccode/challenge` from a native Geetest SDK bridge). |
| D6 | SMS send + SMS login | `x/passport-login/{sms/send,login/sms}` with android_hd sign + device params | Absent | Add `send_sms_code` and `login_by_sms` to `AuthService`, plus a `login_app_auth` param builder matching `buildAndroidSms*Params`. |
| D7 | Password login | `x/passport-login/oauth2/login` with RSA password + device token | Absent | Add `login_by_password`; requires an RSA implementation (see D11). |
| D8 | Safe-center risk flow | `x/safecenter/*` + `oauth2/access_token` | Absent | Add `password_risk` sub-flow (`parse_risk_verify_url`, safe-center send/verify, token exchange). |
| D9 | Official TV-scan authorization | `OfficialQrAuthorizationService` (access_key + app sign, web=android64, tv=TV) | Absent | Add `authorize_official_qr` (prepare/confirm) using the session `access_token` and `sign_for_tv_api` / `sign_for_android_hd`. This is optional for a pure "login to Lan" goal but part of BiliPai parity. |
| D10 | Device transfer | `BiliPaiTransfer*` (encrypted QR, Android Keystore) | Absent | Optional. Cross-platform redesign: ECDH/AES-GCM payload carried in a QR; secrets sealed with Keychain (iOS) / Keystore (Android) via `lan-zig-ffi` or a native bridge. Lower priority than D1-D8. |
| D11 | RSA encryption dependency | `RsaEncryption.encryptPassword` + `encrypt` | No RSA crate in workspace (`Cargo.toml` has md5/sha2/hmac/aes-gcm only) | Add an RSA dep (`rsa` crate with PKCS#1 v1.5, or `ring`). Exact plaintext layout of `encryptPassword` is a **gap** (see 3.2). |
| D12 | Token refresh on Android-HD | `TokenRefreshHelper`; refresh uses the issuing credential family | `refresh_tv_token` exists for TV | Add Android-HD refresh using `ANDROID_HD` credential; keep the "same appkey that issued the token" rule. |
| D13 | QR rendering | ZXing `QRCodeWriter` | Native `qr_matrix.rs` | None; already WebView-free and GPU-renderable. |
| D14 | Multi-account / switch / logout | `AccountSessionStore` etc. | `SessionManager` with generation guard, purpose routing, AES vault | Already at parity or stronger; verify account-switch checkpoint parity with `sync_current_account_session`. |

Net: Lan already covers TV QR (classic), Web QR, Cookie import, refresh, multi-account vault, and QR rendering. The missing pieces are **Android-HD-quality QR (D1)**, **SMS + Geetest (D4-D6, D9)**, **Password + safe-center risk (D7-D8, D11)**, and **Android-HD token refresh (D12)**. None require WebView; all are HTTP + crypto + local UI. Only D4-D8, D11 materially add new Rust code and one dependency.

---

## 2. BiliPai Exact Plugin System

### 2.1 Layer separation (verified)

- `plugin-sdk/src/main/java/com/android/purebilibili/plugin/sdk/` — compile-time Kotlin interfaces. `PluginCapability` enum is exactly: `PLAYER_STATE, PLAYER_CONTROL, DANMAKU_STREAM, DANMAKU_MUTATION, PLAYBACK_CDN, RECOMMENDATION_CANDIDATES, LOCAL_HISTORY_READ, LOCAL_FEEDBACK_READ, NETWORK, PLUGIN_STORAGE, EXTERNAL_MEDIA_PLAYBACK, FEED_SOURCE`. `PluginCapabilityManifest{pluginId, displayName, version, apiVersion, entryClassName, capabilities}`. `Plugin` exposes `capabilityManifest`, `id`, `name`, `version`, `suspend onEnable()`, `suspend onDisable()`.
- Built-in Kotlin plugins are registered in-process via `core/plugin/PluginManager.kt` (`BuiltinPluginRegistry`) and invoked through those interfaces. `PluginManager` provides `getEnabledFeedPlugins()`, `filterFeedItems()`, etc.
- The **runtime** plugin system is BPX, under `app/src/main/java/com/android/purebilibili/core/plugin/bpx/`, `.../json/`, `.../js/`, `.../skin/`, `.../feed/`, `.../web/`.

### 2.2 BPX packaging and runtime format (the exact contract)

#### 2.2.1 Two file formats
- `.bpx.js` → `format = "js"`, `bpxVersion = 2`. Entry: `globalThis.BPX = { manifest, handlers }`. On install, `BpxInstaller.installAndActivate` calls `BpxSandboxRuntime.verifySyntax(...)` (QuickJS parse, 5s timeout). Handlers run in the QuickJS sandbox.
- `.bpx.json` → `format = "json"`, `bpxVersion = 1` or `2`. Declarative only: `rules` (feed.pipe), `skin` (theme.skin), `composer` (comment.composer). No JS engine is used; `BpxInstaller` routes `feed.pipe` to `JsonPluginManager.installOrReplacePlugin` and `theme.skin` to `installSkinFromBpx`.

#### 2.2.2 Manifest schema (`BpxManifest` in `bpx/BpxModels.kt`)
```
bpxVersion: Int (default 2)        id: String (reverse-DNS e.g. "community.author.my_ext")
name: String                       version: String (SemVer)
description, license, licenseNote  author: BpxAuthor{name, biliMid, github, bio, avatar}
mounts: [BpxMount]                 permissions: BpxPermissions
settings: [BpxSettingField]        rules: [Rule]        # v1 feed rule packs
skin: BpxSkinSpec?                 composer: BpxComposerSpec?
minAppVersionCode: Int
```
`BpxMount{slot, id="main", title, entry?, mode?, target?, priority}`. `BpxPermissions{videoContext[], networkDomains[], storage, externalPlayback, clipboardWrite, openExternalLink, draftRead, playerControl, events[]}`.

#### 2.2.3 Slots (exactly 11, from `bpx-env.d.ts`)
`detail.companion`, `action.menu`, `player.track`, `player.control`, `home.lens`, `channel.feed`, `search.source`, `community.craft`, `comment.composer`, `feed.pipe`, `theme.skin`.

Handler contracts per slot: `onOpenSheet` (detail.companion), `onAction` (action.menu), `loadTracks` (player.track), `onPlayerEvent` (player.control), `rerankCandidates` (home.lens), `loadChannelFeed` (channel.feed), `search` (search.source), `enhanceComments` (community.craft), `onComposerAction` (comment.composer script key), `onEvent` (lifecycle).

#### 2.2.4 Lifecycle events (from `BpxLifecycleEventName`)
`installed, updated, enabled, settingsChanged, restored, accountChanged, resumed, player.started, player.position, player.paused, player.ended, player.rateChanged`. Delivered via `handlers.onEvent` / `handlers.onPlayerEvent` only when declared in `permissions.events`.

#### 2.2.5 Sandbox bridge (`BiliPaiBridge` global, frozen)
- `http.get/post/streamSse` — cookie-free, restricted to `permissions.networkDomains`, SSRF-protected.
- `html.parse` — native Jsoup-backed CSS selection (`select`, `selectOne`, `text`, `attr`).
- `crypto` — `md5, sha256, hmacSha256, base64Encode, base64Decode`.
- `storage` — per-extension, account-isolated KV, requires `permissions.storage`, 64 KiB per value, max 128 keys.
- `log(message)` / `log(level, message)`.

#### 2.2.6 Settings DSL (`BpxSettingField.type`)
`header, divider, switch, segment, select, slider, text, secret, stringList`, with `visibleWhen{key, equals}`. Rendered natively by the host.

#### 2.2.7 Sandbox limits (`bpx/BpxQuickJsEngine.kt`, `bpx/BpxSandboxRuntime.kt`)
- Engine: `com.dokar.quickjs.QuickJs` (QuickJS). Default memory limit **24 MiB**, stack **1 MiB** (one code path sets an 8 MiB working limit), native CPU interrupt via `evaluationTimeoutMillis` (>= 500ms) plus coroutine `withTimeout` and `quickJs.interruptEvaluation()`.
- Storage caps: `MAX_STORAGE_VALUE_BYTES = 64 * 1024`, `MAX_STORAGE_KEYS = 128`.
- Slot budgets: `HOME_LENS_TOTAL_BUDGET_MS = 5000`, `PLAYER_TRACK_TOTAL_BUDGET_MS = 18000`; dry-run 6000ms; verifySyntax 5000ms.
- Player control policy (`bpx/BpxPolicy.kt` → `BpxPlayerControlPolicy`): rate clamp `[0.25, 3.0]`, min action cooldown `1500ms`, seek dedupe window `3000ms`, position event interval `5000ms`.

#### 2.2.8 Network guard (`bpx/BpxNetworkGuard.kt`)
HTTPS only; blocks loopback, RFC1918 private, link-local, and `.local`/`.localhost` host suffixes; rejects URLs with credentials; enforces per-manifest domain allowlist.

### 2.3 Registry / index format and signing (verified)

`registry.json` maps to `BpxRegistryManifest` (`bpx/BpxModels.kt`):
```
registryVersion: Int = 1
name: String
maintainer: {name, biliMid, url}
updatedAt: String
publicKeyPem: String?
revokedIds: [String]
extensions: [BpxRegistryExtensionEntry]
```
`BpxRegistryExtensionEntry{id, name, version, minAppVersionCode, slots[], description, downloadUrl, sha256, signature?, authorName, authorBiliMid?, changelog}`.

Signing and trust (`bpx/BpxRegistryManager.kt`, `BpxSignatureVerifier`):
- Signature over the **normalized payload** SHA-256, algorithms tried: `SHA256withECDSA` (default, ECDSA P-256, Android 8+), `Ed25519`, `SHA256withRSA`. `signature` is Base64.
- `sha256` on the entry must equal the installed package hash.
- Key pinning: first-seen `publicKeyPem` is fingerprinted as `SHA-256(publicKeyPem.trim())` (`BpxRegistryKeyPinPolicy.fingerprintOf`); subsequent changes are rejected.
- `revoked.json` lists revoked ids; revocation only affects plugins installed from that same registry.
- Trust status enum: `OFFICIAL_REGISTRY, SIGNATURE_VERIFIED, COMMUNITY_UNVERIFIED, LOCAL_UNVERIFIED, SIGNATURE_INVALID`.
- Official registry default URL: `https://jay3-yy.github.io/BiliPai-Plugins/registry.json`; plugins market moved to repo `jay3-yy/BiliPai-Plugins`.

Real example entry (from `plugins/bpx-cookbook/registry.json`, `updatedAt 2026-12-19T09:46:36.042Z`): `official.player.desc_chapters`, `minAppVersionCode: 685`, `slots: ["player.track"]`, `downloadUrl .../desc-chapters.bpx.js`, `sha256: 64177b3a...`, `signature` Base64 ECDSA.

### 2.4 Compatibility/versioning (`bpx/BpxCompatibility.kt`)
- `CURRENT = 2` (protocol), `REGISTRY = 1`. v2 requires app `V2_BUILD = 685`; `comment.composer` requires `COMPOSER_BUILD = 686`.
- `minAppVersionCode` is enforced independently of protocol. SemVer parse handles numeric identifiers exceeding `Int.MAX_VALUE` and ignores build metadata.

### 2.5 Verified on-disk examples
- `.bpx.js`: `plugins/community-registry/extensions/hello-community.bpx.js` → `globalThis.BPX = { manifest:{bpxVersion:2, id:"community.template.video_card_copy", mounts:[{slot:"action.menu", target:"video_detail"...}], permissions:{videoContext:["metadata"], clipboardWrite:true}, settings:[...]}, handlers:{copySummary(...)} }`.
- `.bpx.json` JSON rule pack: `plugins/samples/advanced_filter.json` and `plugins/bpx-cookbook/declickbait.bpx.json` → `{ bpxVersion, id, name, ..., mounts:[{slot:"feed.pipe"...}], rules:[{condition:{and:[...]}, action:"hide|fold|badge|rewriteTitle"}] }`.
- `.bpx.json` skin: `plugins/bpx-cookbook/three-material-skin.bpx.json` → `mounts:[{slot:"theme.skin"...}], skin:{surfaces:[...], tokens:{light,dark,liquidGlass}}`.
- `.bpx.json` composer: `plugins/bpx-cookbook/comment-keyboard.bpx.json` → `mounts:[{slot:"comment.composer"...}], settings:[{type:"stringList"...}], composer:{tabs:[{layout:"keyboard", keys:[{label, insert:"{{time}}", variants:[...]}]}]}`.
- Standalone skin package: `plugins/samples/winter-cloud-skin/skin-manifest.json` → `UiSkinManifest` (`formatVersion, skinId, displayName, surfaces, assets, colors`), distinct from the BPX `theme.skin` token form.

### 2.6 JSON rule engine semantics (`json/RuleEngine.kt`, `json/JsonRulePlugin.kt`)
- `Rule{field?, op?, value?, condition?, action, style?, pattern?, replacement?, text?, groupLabel?}`.
- Operators: `eq, ne, lt, le, gt, ge, contains, startsWith, endsWith, regex, in`.
- Actions: `hide, highlight, fold, badge, rewriteTitle`.
- Conditions support nested `and`/`or`; depth-bounded (`RuleRegexBudget.MAX_CONDITION_DEPTH`) and cached compiled regex (`CompiledRegexCache`, `RuleRegexBudget` ReDoS guard).
- Fields for video: `title, duration/durationSec, bvid, tid, tname/zoneName, owner.mid, owner.name, stat.{view,like,reply,danmaku,coin,favorite}`; for danmaku: `content, userId, type`.

---

## 3. Slice 6: BiliPai Plugin Compatibility for Lan

### 3.1 Compatibility matrix (what runs 100% natively cross-platform on iOS + Android)

Legend for "Lan native": `100%` = pure Rust logic, no platform SDK; `Bridge` = runs in QuickJS on Rust host with a portable bridge; `Native-only` = no user-installable cross-platform equivalent; `Partial` = maps with constraints.

| BPX slot / capability | Source of behavior in BiliPai | Lan implementation | Cross-platform verdict |
|---|---|---|---|
| `feed.pipe` (rules) | JSON `rules` evaluated by `RuleEngine` | Pure Rust rule evaluator (`rules.rs`), applied to Discover/Dynamic/Search `VideoItem` | 100% |
| `theme.skin` (tokens) | JSON `skin.tokens` (light/dark/liquidGlass) | Map dark tokens + `seekbarAccent` to Lan token system; ignore light and liquidGlass | Partial (Lan is dark-only `#000000`) |
| `comment.composer` (keyboard/tabs) | JSON `composer` + placeholder expansion | Pure Rust placeholder expander + Makepad keyboard widget | 100% |
| `action.menu` | JS `onAction` → `BpxActionMenuResult` (toast/copyText/openUri/sheet) | QuickJS handler + validated result; `copyText`/`openUri` gated by permissions | Bridge |
| `detail.companion` | JS `onOpenSheet` → `BpxSheetDocument` | QuickJS handler + native sheet renderer (blocks: markdown/timestamps/kv/callout/table/form/list/imageCard/actions) | Bridge |
| `player.track` | JS `loadTracks` → danmaku/markers/subtitles | QuickJS handler + feed into `lan-zig-ffi` danmaku engine and player marker/subtitle layers | Bridge |
| `player.control` | JS `onPlayerEvent` → seek/setRate/pause/toast | QuickJS handler + `BpxPlayerControlPolicy` equivalent (rate clamp, cooldown, dedupe) | Bridge |
| `home.lens` | JS `rerankCandidates` → scores | QuickJS handler + reorder Discover recommendation list | Bridge |
| `channel.feed` | JS `loadChannelFeed` → `BpxFeedItem[]` | QuickJS handler + native list; HTTP/HTML via Rust bridge | Bridge |
| `search.source` | JS `search` → `BpxFeedItem[]` | QuickJS handler + aggregated search | Bridge |
| `community.craft` | JS `enhanceComments` → pinnedCard/foldRpids | QuickJS handler + comment list projection | Bridge |
| Built-in `FeedPlugin` / `FeedTransformPlugin` (Kotlin) | Compile-time interface | Replace with Rust trait `FeedFilter` / `FeedTransform` compiled into host, or express as `feed.pipe` BPX | Native-only (host-compiled) |
| Built-in `PlayerPluginApi`, `DanmakuPluginApi`, `PlaybackCdnPlugin`, `RecommendationPluginApi` | Compile-time interfaces | Rust traits compiled into `bili-core`, or remap to `player.track`/`player.control`/`home.lens` BPX | Native-only (host-compiled) or Bridge via BPX slots |
| `CastPluginApi` (Google Cast / DLNA) | Android `Context` + Media3 + Cast SDK | No cross-platform equivalent | Native-only, out of scope |
| `EyeProtectionPluginApi` (overlay/brightness) | Android WindowManager overlay | Platform UI only | Native-only, out of scope |
| `VideoEnhancementPluginApi` (Anime4K/FSR) | Android GPU shaders | Makepad shader possible but not a JS plugin | Native-only |
| `GamepadControlPlugin` | Android input | Platform UI only | Native-only, out of scope |
| WebView sandbox (`core/plugin/web/*`, `BpxHtmlBridge`) | Android WebView | Replaced by Rust native (no WebView in Lan) | N/A (removed) |

Adapter boundaries (the only platform-specific seams for BPX in Lan):
- `openUri` (external HTTPS) → Makepad/app "open URL" per platform (iOS `UIApplication.open`, Android `Intent`).
- `clipboardWrite` → platform clipboard bridge.
- `toast` → Lan in-app hairline toast.
- `seek`/`setRate`/`pause` → Lan player control trait.
- `theme.skin` application → Lan token setter.
- Secrets sealing → Keychain (iOS) / Keystore (Android) via a native bridge; config/state in Rust.

### 3.2 Rust/Zig plugin host crate architecture

Recommended new workspace member: `crates/lan-plugin-host` (add to root `Cargo.toml` `members`). It depends on `bili-core` (HTTP client, `SessionManager`, `SettingsStore`) and exposes a clean API to `lan-app`. Keeping it separate isolates an optional, larger dependency (the JS engine) and keeps `bili-core` lean; a `plugin` submodule inside `bili-core` is the fallback if a separate crate is undesirable.

Proposed module layout:
```
crates/lan-plugin-host/src/
  lib.rs            # PluginHost facade: install, enable, list, dispatch
  manifest.rs       # serde mirrors of BpxManifest/Permissions/Mount/SettingField/Skin/Composer
  registry.rs       # registry.json parse; ECDSA P-256 / Ed25519 / RSA verify; SHA-256 payload; key pinning
  installer.rs      # parse .bpx.js / .bpx.json; atomic per-id .meta.json store; sha256; compatibility gate
  rules.rs          # pure-Rust declarative rule engine (feed.pipe), ReDoS-bounded regex
  skin.rs           # theme.skin token mapping to Lan dark-only tokens
  composer.rs       # comment.composer placeholder expansion ({{time}}, {{selection}}, {{cursor}}, ...)
  sandbox.rs        # QuickJS (rquickjs) runtime: memory limit, stack, interrupt/timeout, frozen bridge
  bridge.rs         # http (reqwest + SSRF guard) / html (html5ever+scraper) / crypto / storage
  slots.rs          # typed slot dispatch + output validation (BpxSheetDocument, BpxFeedItem, tracks, ...)
  policy.rs         # permission checks, player-control rate limit/dedupe, network allowlist
  trust.rs          # BpxTrustStatus, revoked list, fingerprint pinning
  error.rs          # PluginError; converts to bili-core CoreError where needed
```

Dependencies to add at workspace level: `rquickjs` (QuickJS bindings; interpreter, iOS-safe) or `boa_engine` (pure-Rust fallback), `html5ever`/`scraper` (replace Jsoup), `p256`/`ed25519-dalek`/`ring` (registry signature verify), and existing `sha2`/`md5`/`hmac`/`base64`/`reqwest`/`serde_json`. `aes-gcm` (already present) seals `secret` setting values.

Sandboxing design (parity with BiliPai, portable):
- One QuickJS `Runtime`/`Context` per extension invocation; set memory limit (24 MiB), max stack (1 MiB), and an interrupt handler bound to a wall-clock budget per slot (mirror `HOME_LENS_TOTAL_BUDGET_MS = 5000`, `PLAYER_TRACK_TOTAL_BUDGET_MS = 18000`).
- Freeze the bridge and remove `BPX`/globals after loading; expose only `BiliPai.{http,html,crypto,storage,log}`.
- Storage namespaced per `(account identity, extension id)`; enforce 64 KiB/value and 128 keys; secret fields sealed with AES-256-GCM.
- SSRF: HTTPS-only, domain allowlist from `permissions.networkDomains`, block loopback/RFC1918/link-local/`.local`.
- Output validation identical in spirit to `BpxPolicy`: clipboard/openUri permission gating, sheet nav modes, form field bounds, BVID regex, feed item count ≤ 100, player-control rate clamp `[0.25, 3.0]` + cooldown/dedupe.

Zig boundary: `lan-plugin-host` stays pure Rust. `zig-core` continues to own danmaku parsing/rendering (`danmaku_engine`), masks (`mask_parser`), and live codecs (`live_codec`). `player.track` BPX output feeds into `zig-core` via `lan-zig-ffi` exactly as native danmaku does; no plugin logic belongs in Zig.

### 3.3 Pure WP frameless Plugin Center UI flow (Makepad 2.0)

Entry: a standalone full-screen page `插件中心`, reachable from the `我的` (Profile) row and optionally from `关于与诊断`. It is intentionally **not** inside the 8-category Settings tree, consistent with the locked spec that excludes plugins/gamepad/WebDAV from the settings category tree (Section 1.2 of the UI v2 spec).

Visual language (locked): pure `#000000`, Source Han Sans, `#1BA1E2` accents, zero rounded gray cards, WP rectangular toggles, frameless typography, "no middle dot" copy.

Screens and flow:
1. `插件中心` root — top segmented pivot `已安装` / `发现` / `扩展源`. `已安装` groups plugins by slot with one-line WP rectangular toggles; each row shows name, version, slot label, and a trust badge (`官方`, `已验签`, `未验证`, `已吊销`) plus a tripped/error indicator.
2. `发现` — browse a subscribed `registry.json`; slot filter strip; tap a row to open source review.
3. `扩展源` — add/remove registry URL (HTTPS only); show maintainer, `publicKeyPem` fingerprint, and `已验签` badge with pinning status.
4. `审查安装` — manifest summary, human-readable permission list (network domains, clipboard, openUri, playerControl, storage, draftRead, events), declared slots, `sha256`, signature/trust status, source origin; explicit install confirmation with a capability warning.
5. `插件设置` — render the declarative settings DSL (`header/divider/switch/segment/select/slider/text/secret/stringList` with `visibleWhen`) using WP frameless controls; `secret` fields masked and sealed.
6. `诊断` — ring-buffer runtime log, tripped state, dry-run output, uninstall/revoke/update actions.
7. Transitions use the interruptible 3D turnstile sheet (in ~200ms / out ~160ms), consistent with the locked motion spec.

Data sources for the UI (all Rust-side, no WebView): `PluginHost::list_installed()`, `PluginHost::list_registry(url)`, `PluginHost::preview(package)`, `PluginHost::install/enable/disable/uninstall`, `PluginHost::render_settings_schema(id)`, `PluginHost::diagnostics(id)`.

### 3.4 Phased delivery recommendation
- Phase 6a (highest confidence, no JS engine): `.bpx.json` v1 packages only — `feed.pipe` rules, `theme.skin` dark-token mapping, `comment.composer`. Ships a complete Plugin Center (install/list/toggle/settings) with registry signing. Pure Rust.
- Phase 6b: embed QuickJS (`rquickjs`) and the four bridge surfaces; add `.bpx.js` v2 slots `action.menu`, `detail.companion`, `player.track`, `player.control`, `home.lens`, `channel.feed`, `search.source`, `community.craft`.
- Phase 6c (optional): Android-only native equivalents (Cast/DLNA/EyeProtection) as host features, explicitly not BPX-installable.

---

## 3.5 Verified facts vs. unfetched gaps

### Verified from `jay3-yy/BiliPai` source at commit `0343aa5` (quoted files above)
- All six `LoginMethod`s and the full `LoginViewModel` flows, endpoints, signing credentials, and poll codes.
- `plugin-sdk` interfaces and `PluginCapability` enum.
- BPX v2 manifest/slots/permissions/lifecycle/bridge/settings contracts from `bpx-env.d.ts` and `BpxModels.kt`.
- QuickJS engine use (`com.dokar.quickjs`), memory/stack/timeout/storage limits, slot budgets.
- Registry format, signature algorithms, key pinning, revoked list, trust statuses.
- On-disk `.bpx.js`, `.bpx.json` (rules, skin, composer) samples and JSON rule engine semantics.

### Gaps that could NOT be fully verified here (do not extrapolate)
- Exact plaintext layout inside BiliPai `RsaEncryption.encryptPassword(password, key, hash)` — the helper was not located as a standalone file in the fetched tree, so D11's precise byte layout (whether `hash` is pre- or post-pended) is unconfirmed.
- Exact Geetest solving implementation in `CaptchaManager`/`GeetestConfigPolicy` beyond the endpoints and `-105` re-challenge handling (the WebView/H5 Geetest rendering path was not read line by line).
- `BiliPaiTransfer*` crypto internals (key agreement, chunking, Keystore usage) were listed but not read in full; D10 is described at the interface level only.
- Runtime behavior of `rquickjs`/`boa_engine` on iOS in this project is a design proposal, not a measured result; no build was performed (and local toolchain runs are prohibited).
- `theme.skin` light/liquidGlass fidelity in Lan depends on future Lan token expansion; currently dark-only.

### Explicit non-actions (per task hard rules)
- No `cargo`, `rustc`, `zig`, or toolchain installation was run.
- Only this research document was written; no Rust/Zig/HTML source was edited; no `git commit`/`push`.
- Chinese UI copy above contains no U+00B7 middle dots.

---

## Appendix A: Local auth baseline file map
- `crates/bili-core/src/auth/{app_sign,cookie_import,login,qr_matrix,wbi,mod}.rs`
- `crates/bili-core/src/session/{types,manager,store,mod}.rs`
- `crates/bili-core/src/error.rs` (`CoreError`), `crates/bili-core/src/lib.rs`, `crates/bili-core/Cargo.toml`
- `crates/bili-core/src/settings.rs` (8 categories; `AppearanceMotion, PlaybackNativeBridge, DanmakuMask, HomeDynamic, NavigationGestures, AccountPrivacy, OfflineCache, AboutDiagnostics`)
- Workspace members today: `crates/lan-zig-ffi`, `crates/bili-core`, `crates/lan-app` (Slice 6 would add `crates/lan-plugin-host`).

## Appendix B: Key BiliPai identifiers (for cross-checking)
- Appkeys: TV `4409e2ce8ffd12b8`; Android `1d8b6e7d45233436`; Android-HD `dfca71928277209b`; Android64 `783bbb7264451d82` (match local `AppCredential`).
- BPX protocol `CURRENT = 2`, `REGISTRY = 1`, v2 build floor `685`, composer build floor `686`.
- Official registry: `https://jay3-yy.github.io/BiliPai-Plugins/registry.json`; plugin source repo `jay3-yy/BiliPai-Plugins`.
- Sandbox limits: 24 MiB memory, 1 MiB stack, storage 64 KiB/value × 128 keys; player rate `[0.25, 3.0]`, cooldown 1500ms, seek dedupe 3000ms.
