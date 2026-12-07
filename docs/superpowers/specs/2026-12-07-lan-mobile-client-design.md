# 「岚」（Lan）移动端 B 站客户端架构与视觉设计文档

> **项目名称**：岚（Lan）
> **包标识（架构师代决，可通过 CI 覆盖）**：Android `io.github.lan.mobile` / iOS `io.github.lan.mobile`（`--org io.github.lan --app mobile`）
> **最低系统版本（架构师代决）**：Android 8.0（`minSdk = 26`，`targetSdk = 35`，16KB 页对齐 ELF）；iOS 15.0
> **许可证**：GNU General Public License v3.0（GPL-3.0）
> **上游业务与鉴权参考**：[jay3-yy/BiliPai](https://github.com/jay3-yy/BiliPai)（GPL-3.0）
> **本项目仓库地址**：构建期由 GitHub Actions 自动注入 `LAN_REPO_URL=${{ github.server_url }}/${{ github.repository }}`（支持在关于页展示并一键复制/打开；若未注入则回退到可配置默认常量）
> **状态**：Phase 0 设计已获用户审批定稿（确认定名「岚」/Lan，架构采用方案 1 + 1A + 2A + 3 推荐及 4 项架构师代决项；进入 `writing-plans` 实施规划阶段）
> **日期**：2026-12-07

---

## 1. 意图、目标与边界

### 1.1 核心意图
基于 `jay3-yy/BiliPai` 的 B 站协议与安全隔离实践，使用 **Makepad 2.0（纯 GPU 渲染）+ Rust + Zig** 从零构建一款**仅面向 iOS 与 Android 手机端**的高性能 B 站客户端「岚」（Lan）：
- 彻底摆脱 WebView、HTML/CSS、Material 3、Miuix 与液态玻璃外观，打造一套克制、高对比、单手顺手的手机端影音视觉系统；
- 吸收 YouTube Mobile 的影音信息层级与无缝播放动线（无边框主画面、吸顶播放器、轻量底栏、底部抽屉评论、迷你播控条），同时完整保留 B 站社区与 BiliPai 的核心高阶功能；
- 将高帧率弹幕轨道计算、防挡蒙版解析、直播二进制协议解压与媒体分片环形缓冲下沉至零动态库依赖的 Zig 静态库，确保 60/120fps 滑动与弹幕零掉帧。

### 1.2 目标（Goals）
1. **移动端纯 GPU 体验**：全量使用 Makepad 2.0（`app_main!`、`script_mod!`、`PortalList`、`Sdf2d`），单手底栏导航、惯性滑动、下拉刷新、手势返回、安全区（刘海/灵动岛/底部指示条）与虚拟键盘避让。
2. **完整复用 BiliPai 鉴权与账号安全模型**：优先落地 TV-HD 扫码登录与 Cookie 导入，后续补齐短信/密码登录与风控验证；完整保留 WBI 双通道密钥刷新、多账号隔离（`SHA-256(SESSDATA)` Cookie 仓、代际号防串号、`RECOMMENDATION / WATCH_HISTORY / PLAYBACK` 用途路由）及风控游客降级。
3. **BiliPai 核心功能高对标（不含插件）**：覆盖首页（推荐/热门/排行榜/分区/番剧）、动态、直播、搜索、视频播放/弹幕/防挡蒙版/评论/合集/分P/章节、竖屏 Story、后台音频、番剧 PGC、UP 主空间、历史/收藏/稍后再看/离线缓存、消息中心、多账号切换、隐私锁与设置/关于页（含本项目地址与 GPL-3.0 声明）。
4. **高性能 Zig 底层引擎**：`zig-core/` 编译为单文件静态库 `libzig_core.a` + C 头文件 `include/zig_core.h`，通过 `build.rs` 交叉编译到 `aarch64-apple-ios`、`aarch64-apple-ios-sim`、`aarch64-linux-android`，附带完整 `zig build test` 单元测试，零外部动态库依赖。
5. **全流程 CI/CD 构建与验证**：**本机严禁安装工具链或执行本地编译**，所有构建、测试、Clippy、交叉编译与双端打包（Android APK + iOS IPA/App）全部在 GitHub Actions 执行并产生成果证据。

### 1.3 非目标（Non-Goals）
- 不支持桌面端（macOS / Windows / Linux 桌面）或平板分栏布局（CI 中仅跑主机 `cargo test` / `zig build test` 逻辑单测，不做桌面 UI 适配）。
- 不使用任何 WebView、HTML/CSS 渲染或内嵌浏览器页（因此密码/短信登录若触发极验交互验证码，采用外部系统浏览器回调或引导改用扫码/Cookie，不引入 WebView）。
- 不移植 BiliPai 的插件系统与 Android 专属扩展：排除 `plugin`（SponsorBlock / JSON 规则插件）、`anime4k`（Android GLES 插件）、`livesite`（第三方直播源）、`aicu`、`wear`（Wear OS）、`widget` / `tile` / `appfunctions`（桌面小组件/磁贴）、`web`（内置浏览器）。
- 不在本地主机安装 Rust/Zig/Android SDK 或执行编译。

### 1.4 反目标（Anti-Goals — 即使技术上能跑也算失败）
- 在 UI 渲染线程阻塞网络 I/O、磁盘读写或大包解压导致掉帧；
- 切换账号或并发请求时发生 Cookie/HTTP 缓存串号，把 A 账号的私有数据回放给 B 账号；
- UI 退化为默认 AI 模板（紫蓝渐变、同质化阴影卡片、暖米色+陶土橙、纯黑+刺眼朱红/酸绿、全大写眉标、`A · B · C` 拼接元数据）；
- 忽略 Makepad 2.0 布局/批处理规则导致界面 0 高度不可见或文字被背景遮挡；
- 违反 GPL-3.0 协议或遗漏 `jay3-yy/BiliPai` 与本项目的仓库地址及版权声明。

---

## 2. 架构选型记录（Approaches）

在核查上游 `makepad/makepad`（主干分支 `main`，锁定 Commit `15cf31c3a0f67f762acf7c382b8322554b6415d3`）后，确认以下外部现实约束：
1. Makepad 2.0 原生已提供 `WindowGeom.safe_area_insets`、`VirtualKeyboardEvent`/`KeyboardView` 与 `MatchEvent::handle_back_pressed`。
2. Makepad 内置 `Video` 组件在 Android 走 `android.media.MediaPlayer`、iOS 走 `AVPlayer`，仅接受单个 URL 且不支持自定义 HTTP Header（B 站 CDN 缺 `Referer` 会返回 403），也无法直接消费 B 站音视频分离的 `.m4s` DASH 流。
3. `cargo-makepad android` 直接使用 `javac + d8 + aapt2` 对 `android.jar` 打包，**不使用 Gradle**。

基于上述约束对比了三种方案：

| 方案 | 核心机制 | 权衡 | 结论 |
|------|----------|------|------|
| **方案 1：本地 Loopback 流媒体代理（Rust + Zig 环形缓冲）+ 零 Gradle 分阶硬解（1A）** | `bili-core` 起 `127.0.0.1` 令牌鉴权代理携带 B 站 Header 拉流写入 `zig-core` 环形缓冲；抽象 `PlaybackBackend` Trait：`NativeVideoBackend`（永久保留）在 iOS 跑完整 fMP4-HLS/`AVPlayer` 硬解、在 Android Phase 3 跑稳定 `durl` 渐进流（最高 1080P 精准 Seek/倍速，同时作为永久兜底）；Phase 4 横向接入 `AndroidNdkDashBackend`（纯 NDK `AMediaExtractor + AMediaCodec -> Makepad OesDecodeSurface + AAudio`，零 Gradle 解锁 4K/60fps/HEVC/AV1/Hi-Res）；CI 前置到 Phase 1 | 100% 兼容上游 `makepad` 零 Gradle 打包、无废弃过渡代码、CI 排错风险最低、终态性能与全自研持平 | **已采纳（用户确认：方案 1 + 1A）** |
| **方案 2：双端全自研硬解管线（VideoToolbox + NDK MediaCodec）** | 完全绕开 `AVPlayer`/`MediaPlayer`，自写 fMP4 解复用、硬解帧输出到 `VideoYuvTexturesReady`、音频走 `cx.audio_output()` | 双端行为完全统一；但需自研 A/V 时钟同步、Seek 冲刷、锁屏后台播控，Phase 3 周期与风险高 3–4 倍 | 否决 |
| **方案 3：Android 改自定义 Gradle 壳接 Media3 ExoPlayer** | 放弃 `cargo-makepad android`，独立维护 Gradle 工程接入 ExoPlayer | Android DASH 一步到位；但脱离 `cargo-makepad` 工具链，长期跟随 Makepad 上游升级极易断裂 | 否决 |

### 2.1 上游 Makepad 依赖与移动端清单定制策略（架构师代决）
- **Rust 框架层不 Fork**：`makepad-widgets` 直接锁定上游 `https://github.com/makepad/makepad` `main` 分支精确 Commit `15cf31c3a0f67f762acf7c382b8322554b6415d3`。
- **iOS 清单零魔改**：直接使用上游 `cargo-makepad` 内置的 `[package.metadata.makepad.ios] info_plist = "ios/Info.plist"` 合并能力，声明 `CFBundleDisplayName`、`UIBackgroundModes: [audio]`、`NSFaceIDUsageDescription` 与仅限 `127.0.0.1`/`localhost` 的 `NSAppTransportSecurity` 例外。
- **Android 零补丁原生模板机制**：核查上游 `cargo-makepad/src/android/compile.rs` 确认其原生支持 `<crate>/resources/android/AndroidManifest.xml.template` 模板覆盖与 `<crate>/resources/android/res/` 资源自动合入（同时默认已含 `minSdk=26`、`targetSdk=35`、`USE_BIOMETRIC`、`WAKE_LOCK`、`enableOnBackInvokedCallback="true"`）。因此无需任何 CI 补丁脚本或 Gradle，直接通过仓库内声明式文件：
  1. `crates/lan-app/resources/android/res/xml/network_security_config.xml`：严格限定仅 `127.0.0.1` 与 `localhost` 允许明文 HTTP（全网其余域名仍强制 HTTPS）；
  2. `crates/lan-app/resources/android/AndroidManifest.xml.template`：绑定 `android:networkSecurityConfig="@xml/network_security_config"` 并在 Phase 4 追加 `FOREGROUND_SERVICE` / `FOREGROUND_SERVICE_MEDIA_PLAYBACK` 权限及 `LanMediaPlaybackService` 声明。
  全程零 Gradle、零工具链 Fork，跟随上游 Makepad 升级成本趋近于零。

---

## 3. 总体系统架构与 Workspace 边界

### 3.1 仓库目录拓扑
```text
bilibili/                              # 仓库根目录（GPL-3.0）
├── LICENSE                            # GNU GPL v3.0 完整文本
├── THIRD_PARTY_NOTICES.md             # BiliPai / Makepad / brotli-dec 等来源与许可声明
├── Cargo.toml                         # Rust Workspace 根配置
├── rust-toolchain.toml                # 固定 CI 使用的 Rust 工具链与移动端 targets
├── .github/
│   └── workflows/
│       ├── ci.yml                     # Push/PR：Zig单测 + Rust单测 + Clippy + Android APK + iOS 侧载 IPA
│       └── release.yml                # Tag v*：GitHub Releases Android APK + iOS IPA（配 Secret 自动签名，不维护 .aab）
├── scripts/
│   └── package-ios-ipa.sh             # 将 aarch64-apple-ios 设备产物打包为可侧载未签名 .ipa（或配合 Secrets 签名）
├── zig-core/                          # Zig 静态库引擎（零外部动态库依赖）
│   ├── build.zig                      # 交叉编译 static lib + 静态编入 vendor/brotli-dec + zig build test
│   ├── build.zig.zon
│   ├── include/
│   │   └── zig_core.h                 # 权威 C ABI 头文件
│   ├── vendor/
│   │   └── brotli-dec/                # 上游纯 C Brotli 解码器源码（MIT，~60KB，仅解码）
│   └── src/
│       ├── lib.zig                    # C ABI 导出入口与统一错误码
│       ├── danmaku_engine.zig         # 高帧率弹幕轨道分配、碰撞避让与速度计算
│       ├── mask_parser.zig            # .webmask（GZIP+SVG栅格化）与 .mobmask（1bpp位图）解析
│       ├── live_codec.zig             # 直播 WS 16B Big-Endian 封包/递归解压（Zlib + Brotli）
│       └── ring_buffer.zig            # 媒体分片有界环形缓冲（支持 Seek/Watermark）
├── crates/
│   ├── lan-zig-ffi/                   # 安全 Rust FFI 封装 + build.rs 自动调用 zig build
│   │   ├── build.rs                   # 按 Cargo TARGET 映射 Zig target 产出 libzig_core.a 并静态链接
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── raw.rs                 # 与 zig_core.h 严格对齐的 extern "C" 声明
│   │       ├── danmaku.rs             # 安全 RAII 封装 DanmakuEngine
│   │       ├── mask.rs                # 安全封装 MaskDecoder
│   │       ├── live_codec.rs          # 安全封装 LivePacketCodec
│   │       └── ring_buffer.rs         # 安全封装 MediaRingBuffer
│   ├── bili-core/                     # 纯 Rust 业务、鉴权、API、离线缓存与本地流代理（无 UI 依赖）
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── auth/                  # 移植自 BiliPai：AppSign / WBI / TV-HD扫码 / Cookie导入 / 刷新 / 短信密码
│   │       ├── session/               # SessionStore Trait、多账号存储、Cookie 隔离仓、用途路由、BUVID3
│   │       ├── http/                  # reqwest 客户端池、动态 Referer/Origin、Header 策略、游客降级
│   │       ├── api/                   # 推荐/热门/分区/动态/直播/搜索/详情/评论/番剧/空间/历史/收藏/消息
│   │       ├── media/                 # DASH/durl 解析、Loopback 代理、iOS fMP4-HLS、Live HLS 代理、Android NDK DASH 后端、离线缓存
│   │       └── live/                  # 直播 WS 连接状态机（调用 lan-zig-ffi::live_codec）
│   └── lan-app/                       # Makepad 2.0 手机端 GPU UI 层（iOS & Android）
│       ├── ios/
│       │   └── Info.plist             # 通过 package.metadata.makepad.ios.info_plist 自动合并
│       ├── resources/
│       │   └── android/               # 原生 AndroidManifest.xml.template 与 res/xml/network_security_config.xml
│       └── src/
│           ├── lib.rs                 # 模块注册顺序控制 + app_main!(App)
│           ├── app.rs                 # 顶层状态树（Elm Store）+ MatchEvent + 异步通道桥接
│           ├── theme.rs               # mod.themes.lan_dark / lan_light Design Tokens
│           ├── bridge/                # 异步 Tokio <-> Makepad SignalToUI 桥 + 平台 SessionStore/亮度音量桥
│           ├── widgets/               # 可复用纯展示组件（视频卡片、胶囊条、二维码矩阵、底栏、迷你播放器、弹幕层）
│           └── pages/                 # 各业务容器页（首页、动态、直播、搜索、播放页、登录、我的、空间、消息、设置、关于）
└── docs/
    └── superpowers/
        ├── specs/                     # 设计文档
        └── plans/                     # 实施计划
```

### 3.2 线程模型与单向数据流（Makepad 2.0 Judgment Anchors）
严格遵循 **Elm 架构 + Presentational/Container 拆分 + 零阻塞 UI 线程**：
1. **UI 线程（Makepad 主线程）**：只负责帧绘制（`draw_walk`）、触控命中（`Hit`）、轻量动画（`Animator` / `NextFrame`）与渲染状态投影。严禁执行任何同步网络、磁盘加解密或阻塞锁。
2. **后台运行时（`bili-core` 独立 `tokio` 多线程 Runtime）**：承载所有 HTTP/WS 请求、会话持久化、本地 Loopback 代理、图片解码缓存与离线下载。
3. **跨线程通信（单一权威通道）**：
   - UI → 后台：`tokio::sync::mpsc::UnboundedSender<CoreCommand>`（发请求、切换账号、控制播放代理、发弹幕/评论）。
   - 后台 → UI：`crossbeam_channel::Sender<CoreEvent>` + `SignalToUI::set_ui_signal()`（Makepad 官方唤醒信号，唤醒 `MatchEvent::handle_signal` 批量消费事件并更新 `AppState` 后触发局部 `redraw` / `PortalList` 刷新）。
   - 实时高频帧数据（如播放器当前播放时间 `ms`、缓冲进度、音频振幅）：使用无锁 `Arc<AtomicU64>`，由 `NextFrame` 直接读取驱动 `zig-core` 弹幕引擎步进，不走事件队列分配。
4. **组件拆分规则**：
   - **展示型组件（Presentational）**：仅含 `#[live]` 属性与 `#[deref] view: View`，不持有业务逻辑或网络句柄（如 `VideoCardSingle`、`VideoCardGrid`、`ChipPill`、`DanmakuCanvas`、`QrMatrixView`）。
   - **容器型组件（Container）**：含 `#[rust]` 状态，统一由顶层 `App` 或当前页面协调器派发 `CoreCommand` 并回传 `CoreEvent`。
   - **浮层/弹窗归属**：所有底部抽屉（评论抽屉、画质/倍速/弹幕设置面板、账号用途切换面板、操作菜单）全部提升至顶层 `Root` 的 Overlay 层（`Modal` / `SlidePanel` + `walk.abs_pos`），绝不作为局部子视图用 `margin` 强行溢出。

---

## 4. 原项目 `jay3-yy/BiliPai` 登录、WBI 与多账号隔离协议提取清单

以下协议细节均从 `jay3-yy/BiliPai` 源码实测审计提取，将完整移植至 `crates/bili-core/src/auth/` 与 `crates/bili-core/src/session/`，剥离所有 Android 专属依赖（`Context` / `SharedPreferences` / `DataStore` / `AndroidKeyStore` / `Retrofit` / `OkHttp`），并标注源文件来源以遵守 GPL-3.0。

### 4.1 APP 签名凭证与算法（参考 `core/network/AppSignUtils.kt`）

| 平台常量 | `appkey` | `appsec` | 签名算法 | 适用场景 |
|----------|----------|----------|----------|----------|
| `ANDROID_HD`（扫码主力） | `dfca71928277209b` | `b5475a8825547a4fc26c7d518eaaa02e` | `signEncoded`：按键字典序排序 -> `percentEncode(k)=percentEncode(v)`（空格编码为 `%20`，非 `+`）用 `&` 拼接 -> 末尾拼 `appsec` -> 小写 32 位 MD5 | **TV-HD 扫码申请/轮询**、短信/密码登录、HD 首页推荐、高画质 `playurl` |
| `TV`（旧版兼容） | `4409e2ce8ffd12b8` | `59b43e04ad6965f34319062b478f83dd` | `sign`（原始值排序拼接 + MD5）或 `signEncoded`（TV API） | 旧版 TV Token 刷新（`h5/refresh`）、TV 投屏 `playurl` |
| `ANDROID` | `1d8b6e7d45233436` | `560c52ccd288fed045859ed18bffd973` | `sign` / `signEncoded` | Android `playurl` 鉴权（仅匹配 `android` 平台 token） |
| `ANDROID64` | `783bbb7264451d82` | `2653583c8873dea268ab9386918b1d65` | `signEncoded` | 已登录端扫描授权 Web/TV 二维码（`check`/`scene`/`confirm`） |

> **关键不变量**：通过哪组 `appkey/appsec` 获得的 `access_token`，后续调 `playurl` 或 APP API 时必须记录 `access_token_platform`（`"android_hd"` / `"tv"` / `"android"`）并使用对应签名组，禁止混签。

### 4.2 登录流程协议清单

#### A. TV-HD 扫码登录（Phase 1 核心优先级，参考 `SessionRepository.kt` / `LoginViewModel.kt` / `ApiClient.kt`）
1. **申请二维码**：
   - `POST https://passport.bilibili.com/x/passport-tv-login/qrcode/auth_code`
   - 参数以 **Query 参数** 传递（`signEncoded` 使用 `ANDROID_HD`）：
     `local_id=0`, `platform=android`, `mobi_app=android_hd`, `ts=<unix_sec>`, `appkey=dfca71928277209b`, `sign=<md5>`
   - 返回：`{ code: 0, data: { url, auth_code } }`。`url` 交由前端用纯 Rust `qrcode` 矩阵 + Makepad GPU 渲染高清无锯齿二维码。
2. **轮询状态（每 2 秒一次，切换页面或刷新时立即取消旧任务）**：
   - `POST https://passport.bilibili.com/x/passport-tv-login/qrcode/poll`
   - 参数以 **Query 参数** 传递（`signEncoded` 使用 `ANDROID_HD`）：
     `auth_code=<auth_code>`, `local_id=0`, `ts=<unix_sec>`, `appkey=dfca71928277209b`, `sign=<md5>`
   - 状态码处理：
     - `0`：确认成功 -> 提取 `data.mid`、`data.access_token`、`data.refresh_token` 及 `data.cookie_info.cookies[]`（必须含非空 `SESSDATA`，同时提取 `bili_jct`、`buvid3`、`DedeUserID` 等全部 Cookie），以 `access_token_platform = "android_hd"` 原子保存，并执行登录态同步（见 4.2.D）。
     - `86039`：未扫码，继续轮询。
     - `86090`：已扫码待确认，UI 切换至「已扫码，请在手机 B 站确认」。
     - `86038`：二维码过期，停止轮询并提示点击刷新。
3. **Web 扫码登录备用路径**（同时保留在 `bili-core` 供极端风控切换）：
   - `GET https://passport.bilibili.com/x/passport-login/web/qrcode/generate` -> `{ url, qrcode_key }`
   - `GET https://passport.bilibili.com/x/passport-login/web/qrcode/poll?qrcode_key=...` -> 响应体 `data.code`（`0` 成功 / `86101` 未扫 / `86090` 待确认 / `86038` 过期），成功时从 HTTP 响应头 `Set-Cookie` 解析完整 Cookie 字典。

#### B. Cookie 导入登录（Phase 1 核心优先级，参考 `LoginCookieImportPolicy.kt` / `LoginViewModel.kt`）
1. **解析规则（`parse_login_cookie_header`）**：
   - 按行切分 -> 去除行首 `Cookie:` / `cookie:` / `Set-Cookie:` / `set-cookie:` -> 按 `;` 切分 -> 按首个 `=` 分割键值对并去除首尾引号与空白；
   - 校验必须包含非空 `SESSDATA`，同时提取 `bili_jct`、`buvid3`、`DedeUserID` 及所有附加键值对；
   - 校验值字符合规（ASCII `0x21..=0x7E` 且不含 `;`、`"`、`\`，防止 Header 注入）。
2. **隔离校验**：
   - 发起 `GET https://api.bilibili.com/x/web-interface/nav`，通过**显式一次性 `Cookie` Header** 发送（标记 `explicit_cookie = true`，**绝不覆盖当前活跃账号的 Cookie 仓**）；
   - 仅当 `code == 0 && data.isLogin == true && data.mid > 0` 时，才原子保存为新会话并切换到该账号。

#### C. Token 刷新（Phase 1，参考 `TokenRefreshHelper.kt`）
- 仅对 `access_token_platform == "tv"` 且存在 `refresh_token` 的会话生效，受单飞异步互斥锁保护：
  - `POST https://passport.bilibili.com/x/passport-tv-login/h5/refresh`（FormBody，`TV_APP_KEY` 签名）：`access_key`, `refresh_token`, `appkey`, `ts`, `sign`；
  - 刷新前快照当前 `expected_session`，响应返回后比对会话未发生切换再原子更新新 Token 与 `cookie_info`。

#### D. 登录后同步（`sync_current_account_session`，参考 `LoginViewModel.kt:955-974`）
- 记录写前 `expected_identity = (mid, generation)` -> 清空运行时共享 Cookie/HTTP 缓存 -> 调 `GET /x/web-interface/nav` 校验 `isLogin && mid > 0` -> 校对 `identity` 未在请求期间被用户切换 -> 更新 `mid`、`uname`、`face`、`vip`、`DedeUserID` 并 `upsert` 到多账号列表。

#### E. 后续阶段预留：短信验证码 / 密码登录 + 安全中心风控（Phase 4 / Post-MVP，参考 `LoginAppAuthPolicy.kt` / `PiliPlusLoginIdentityPolicy.kt`）
- 独立生成并持久化 `AndroidHdLoginIdentity`（`buvid = "XY" + md5[2] + md5[12] + md5[22] + md5`，`device_id = md5(16B rand + 6B BCD datetime + 8B rand) + checksum_hex`），禁止与 Web `buvid3` 混用；
- 通用参数：`appkey=dfca71928277209b`, `build=2001100`, `mobi_app=android_hd`, `platform=android`, `channel=master`, `c_locale=zh_CN`, `s_locale=zh_CN`, `statistics={"appId":5,"platform":3,"version":"2.0.1","abtest":""}`，请求头携带 `app-key: android_hd`、`buvid`、`bili-http-engine: cronet`、`env: prod`、`x-bili-trace-id`；
- 接口：`GET /web/generic/country/list`、`GET /x/passport-login/web/key`（RSA 加密密码及 16 位随机设备令牌 `dt`）、`POST /x/passport-login/sms/send`、`POST /x/passport-login/login/sms`、`POST /x/passport-login/oauth2/login`；命中 `status == 2` 时走 `/x/safecenter/user/info` -> `/x/safecenter/captcha/pre` -> `/x/safecenter/common/sms/send` -> `/x/safecenter/login/tel/verify` -> `/x/passport-login/oauth2/access_token`。

### 4.3 WBI 签名与密钥刷新机制（参考 `WbiUtils.kt` / `WbiKeyManager.kt`）
1. **密钥获取与双通道刷新（单飞 `tokio::sync::Mutex` 防并发雪崩）**：
   - **主通道**：`POST https://api.bilibili.com/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket`
     - Query：`key_id=ec02`, `hexsign=HMAC-SHA256(key="XgwsnGZ1p", data="ts{unix_sec}")`（小写 hex）, `context[ts]={unix_sec}`, `csrf={bili_jct_or_empty}`
     - 从 `data.nav.img` 与 `data.nav.sub` 截取最后一个 `/` 后、`.` 前的文件名作为 `img_key`、`sub_key`；有效期 `expires_at = (created_at + ttl) * 1000`；提前 **30 分钟**判定过期，剩余不足 **1 小时**触发后台预刷新。
   - **回退通道**：若主通道失败或返回空，回退 `GET https://api.bilibili.com/x/web-interface/nav`，从 `data.wbi_img.img_url` / `sub_url` 提取 `img_key` / `sub_key`，兜底有效期 **24 小时**。
   - **失效自动重试**：业务接口返回 `-352` / `-403` / `-412` 时，可显式使 WBI 缓存失效并强制刷新一次重试。
2. **WBI 签名算法（`wbi_sign`）**：
   - 拼接 `orig = img_key + sub_key`，按固定 64 位映射表 `MIXIN_KEY_ENC_TAB` 重排并截取前 32 字符得 `mixin_key`：
     `[46,47,18,2,53,8,23,32,15,50,10,31,58,3,45,35,27,43,5,49,33,9,42,19,29,28,14,39,12,38,41,13,37,48,7,16,24,55,40,61,26,17,0,1,60,51,30,4,22,25,54,21,56,59,6,63,57,62,11,36,20,34,44,52]`
   - 对所有输入参数值过滤非法字符 `[!'()*]`，写入 `wts = unix_sec.to_string()`；
   - **可选风控指纹参数**（默认关闭，禁止污染 `/x/player/wbi/playurl`，仅搜索/空间等调用方显式开启）：`dm_img_list=[]`、`dm_img_str`、`dm_cover_img_str`、`dm_img_inter`；
   - 按 Key 字典序排序，对 Value 做 RFC3986 编码（空格 `%20`、`*` `%2A`、`~` 不编码），拼成 `k1=enc(v1)&k2=enc(v2)...`，末尾拼 `mixin_key` 计算小写 MD5 得 `w_rid`，将 `w_rid` 加入参数表。

### 4.4 多账号会话隔离与 `SessionStore` 抽象（参考 `AccountCookieSession.kt` / `AccountSessionStore.kt` / `AccountPurposeRouting.kt` / `BuvidManager.kt`）

#### 核心安全隔离边界
1. **按会话独立加密 Cookie 仓**：每个账号会话以 `storage_key = hex(SHA-256(sess_data))` 作为隔离键存储完整 Cookie 字典；首次缺失 `buvid3` 时自动生成 `{uuid}infoc` 并稳定绑定在该会话上。
2. **请求固定会话（防并发串号）**：HTTP 请求发出前即解析并冻结 `AccountCookieSession`；迟到的 HTTP 响应里 `Set-Cookie` **只能回写到当初发出该请求的会话仓**，绝不能污染当前已切换的新账号。
3. **代际护栏（`AccountSessionIdentity { mid: Option<u64>, generation: u64 }`）**：每次有效账号切换或登出单调递增 `generation`；任何异步页面请求（推荐流、历史、收藏、登录同步）返回时先校验 `identity` 是否仍是当前代际，过期结果直接丢弃；切号/登出时强制清空 HTTP 磁盘与内存缓存。
4. **多账号用途路由（`AccountPurpose`）**：
   - `Main`（主账号）：默认承载点赞、投币、收藏、评论、私信、关注等所有互动；
   - `Recommendation`（推荐/搜索/热门/排行榜路由）：覆盖 `/x/web-interface/wbi/index/top/feed/rcmd`、`/x/v2/feed/index`、`/x/web-interface/popular*`、`/x/web-interface/ranking/v2`、`/x/web-interface/wbi/search/*` 等 GET 请求；
   - `WatchHistory`（播放心跳与历史记录上报）：覆盖 `POST /x/click-interface/web/heartbeat`、`/x/v2/history/report`，发送前将 FormBody 中的 `csrf`/`csrf_token` 与 `mid` 自动重写为目标用途账号的值；
   - `Playback`（独立取流账号，如独立大会员账号）：覆盖 `/x/player/wbi/playurl`、`/x/player/playurl`、`pgc/player/web/v2/playurl` 及对应的 `ExClimbWuzhi` 设备激活，强制 `Cache-Control: no-store`。
5. **关键请求头与风控策略**：
   - 仅对 B 站自有域名（`bilibili.com`、`bilibili.tv`、`biliapi.net`、`biliapi.com`、`hdslb.com`、`bilivideo.com`、`bilivideo.cn`）附加默认 `Referer`/`Origin`（按 `bvid`/空间/直播/弹幕/动态/收藏夹路径动态匹配）；
   - `/x/player/wbi/playurl` 与 `/x/internal/gaia-gateway/ExClimbWuzhi` 注入专用身份头：`User-Agent: Dart/3.6 (dart:io)`、`Referer: https://www.bilibili.com`、`env: prod`、`app-key: android64`、`x-bili-aurora-zone: sh001`、以及由当前发送 Cookie 中 `DedeUserID` 算出的 `x-bili-mid` 与 `x-bili-aurora-eid`（ASCII 字节逐位异或 `"ad1va46a7lza"` 后做无填充 Base64）；
   - 每个会话进程内至多激活一次 `POST /x/internal/gaia-gateway/ExClimbWuzhi`（`buvid3` 激活）；
   - 保留独立 `guest_client`（全新临时 `buvid3`，不落盘 Cookie），用于主账号遭遇 `-351` 风控时的播放/详情只读降级。

#### 跨平台 `SessionStore` Trait 契约
剥离 Android `KeyStore`/`DataStore`/`SharedPreferences`，在 `crates/bili-core/src/session/store.rs` 定义统一异步接口：
```rust
#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn load_vault(&self) -> Result<SessionVault, StoreError>;
    async fn save_vault(&self, vault: &SessionVault) -> Result<(), StoreError>;
    async fn load_cookie_jar(&self, storage_key: &str) -> Result<Option<CookieMap>, StoreError>;
    async fn save_cookie_jar(&self, storage_key: &str, cookies: &CookieMap) -> Result<(), StoreError>;
    async fn delete_cookie_jar(&self, storage_key: &str) -> Result<(), StoreError>;
    async fn load_wbi_cache(&self) -> Result<Option<PersistedWbiKeys>, StoreError>;
    async fn save_wbi_cache(&self, keys: &PersistedWbiKeys) -> Result<(), StoreError>;
}
```
- **iOS 实现 (`IosKeychainSessionStore`)**：优先调用 Apple `Security.framework`（`SecItemAdd` / `SecItemUpdate` / `SecItemCopyMatching` / `SecItemDelete`，`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`），主密钥或小体积 Vault 存 Keychain，Cookie 仓用该主密钥经 AES-256-GCM 加密落盘到 `Application Support/lan/`。**无签名侧载降级策略（架构师代决）**：若 CI 未签名或无 Keychain Entitlement 导致 `SecItemAdd`/`SecItemCopyMatching` 返回 `errSecMissingEntitlement (-34018)`，自动降级为应用沙盒独占的 AES-256-GCM 加密密钥文件（权限 `0600`、`NSFileProtectionCompleteUntilFirstUserAuthentication`），并在「设置 → 安全」明确提示当前为沙盒加密模式，确保未签名侧载 `.ipa` 登录与多账号功能 100% 可用。
- **Android 实现 (`AndroidSecureSessionStore`)**：通过 Makepad 现有 JNI 上下文调用 `android.security.keystore` 生成/读取 `AES/GCM/NoPadding` 密钥（零 Gradle 依赖，全部在 `android.jar` 内），将加密密文原子写入 `context.getFilesDir()/lan_vault/`（写临时文件再 `rename`，防止掉电损坏）。
- **测试实现 (`MemorySessionStore` / `FileCipherSessionStore`)**：供 `bili-core` 单元测试与 CI 使用，完整验证加密落盘、密钥轮换、解密失败不覆盖旧密文等边界行为。

---

## 5. BiliPai 核心功能对标与分期范围

| 模块 | BiliPai 参考模块 | 「岚」产品形态与能力 | 交付阶段 |
|------|------------------|----------------------|----------|
| 账号与多号隔离 | `login/`, `profile/`, `AccountSessionStore` | TV-HD 扫码（GPU 矢量二维码）、Cookie 导入、多账号切换、用途路由（推荐/历史/取流）、Token 刷新与退出清理；后续补齐短信/密码登录 | Phase 1（内核）+ Phase 2（UI）+ Phase 4（短信/密码） |
| 首页与发现 | `home/`, `category/`, `partition/` | 顶部横向频道胶囊（推荐 / 热门 / 排行榜 / 分区 / 番剧 / 稍后再看）+ 一键切换「单列大屏流（YT 沉浸风格）」与「双列高密流（B 站经典）」+ 下拉刷新 + `PortalList` 无限滚动 | Phase 2 |
| 播放器与视频详情 | `video/`, `core-player/`, `comment/`, `danmaku-engine/` | 吸顶 16:9 播放区 + 全屏横竖屏切换 + 底部收缩迷你播控条；滑动调进度/左亮度/右音量/长按倍速；DASH 画质与音轨切换、分P/合集/章节、三连（赞/币/藏）、相关推荐、楼中楼评论与表情；Zig 驱动 120fps GPU 弹幕 + 防挡蒙版 + 发弹幕 | Phase 3 |
| 动态与关注 | `dynamic/`, `following/` | 顶部关注 UP 主横向头像筛选条 + 全类型动态流（视频/图文/转发/预约）+ 点赞/评论/转发 | Phase 3/4 |
| 直播间与直播弹幕 | `live/`, `socket/DanmakuProtocol` | 关注开播 + 直播分区 + **HLS 直播流经本地 Loopback 代理播放**（复用代理，延迟 ~8–15s，不做 FLV 转封装）+ Zig 解包 WS 二进制弹幕（Zlib + Brotli）/人气值/醒目留言 | Phase 3（引擎）+ Phase 4（页面） |
| 搜索 | `search/` | 顶部常驻搜索栏、搜索联想、热搜榜、历史记录、综合/视频/番剧/直播/用户分栏与排序筛选 | Phase 2（入口与视频搜索）+ Phase 4（全分类） |
| 番剧 PGC / 竖屏 Story / 后台音频 | `bangumi/`, `story/`, `audio/` | 番剧详情/选集/追番、竖屏沉浸 Story 滑动流、**系统级后台音频播控**（iOS `AVAudioSession` + `MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`；Android Foreground `Service` + `MediaSession` 通知栏/锁屏控制） | Phase 4 |
| 我的 / 资料库 / 空间 / 消息 | `personal/`, `list/`, `watchlater/`, `download/`, `space/`, `message/`, `article/` | 观看历史（含搜索/暂停记录）、收藏夹与合集管理、稍后再看、**应用内前台下载离线 DASH 缓存与离线播放**、UP 主空间、消息中心（回复/@/赞/私信）、图文专栏阅读 | Phase 4 |
| 设置、隐私与关于 | `settings/`, `privacy/` | 深浅双主题切换、单/双列默认视图、默认画质/编码偏好、播放后端切换开关、弹幕字号/速度/透明度/防挡开关、缓存清理、**系统生物识别隐私锁（Face ID / 指纹 + 本地 PIN 兜底 + 后台任务防窥 `FLAG_SECURE`/模糊罩）**、**关于页（显示「岚」版本号、本项目 GitHub 仓库地址、GPL-3.0 协议全文入口、上游 `jay3-yy/BiliPai` 开源致谢）** | Phase 2（基础设置与关于页）+ Phase 4（完整项） |
| 明确排除 | `plugin/`, `anime4k/`, `aicu/`, `livesite/`, `web/`, `wear/`, `widget/`, `tile/`, `appfunctions/` | 不移植第三方插件框架、WebView 壳、Wear OS 与桌面小组件 | 不实施 |

---

## 6. Zig 高性能底层引擎规范（`zig-core/` & `crates/lan-zig-ffi`）

### 6.1 构建与静态链接规范
- **零外部动态库依赖**：`zig-core/build.zig` 产出单一静态库 `libzig_core.a`（并导出 `include/zig_core.h`）。其中 Zlib/Gzip 解压直接使用 Zig 标准库 `std.compress.flate`；直播 `proto_ver=3` 所需的 Brotli 解压将纯 C `brotli-dec` 解码器源码（MIT 许可，仅 decoder ~60KB，无 libc 以外依赖）通过 `b.addCSourceFiles` 静态编译并归档进同一个 `libzig_core.a`。
- **`build.rs` 交叉编译映射**（支持通过环境变量 `LAN_ZIG_BIN` 指定 zig 路径，默认 `zig`）：

| Rust `TARGET` | Zig `-Dtarget` | 备注 |
|---------------|----------------|------|
| `aarch64-apple-ios` | `aarch64-ios` | iOS 真机 |
| `aarch64-apple-ios-sim` | `aarch64-ios-simulator` | iOS 模拟器（Apple Silicon CI） |
| `aarch64-linux-android` | `aarch64-linux-android` | Android ARM64 主力目标 |
| `x86_64-linux-android` | `x86_64-linux-android` | Android 模拟器（可选） |
| `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu` | `native` | CI 主机 `cargo test` |

- 所有 C ABI 函数返回显式 `LanStatus` 枚举（`0 = OK`，负数为参数无效/越界/损坏/超限/内存不足），所有跨 FFI 内存遵循「**谁分配、谁释放**」原则，Rust 侧由 RAII 包装类型保证 `Drop` 释放，禁止跨语言裸指针逃逸。

### 6.2 四大核心子系统 C ABI 契约

1. **高帧率弹幕轨道分配与碰撞避让引擎（`danmaku_engine.zig`）**
   - **输入**：`LanDanmakuInput { id: u64, start_ms: u32, duration_ms: u32, mode: u8 (1滚动/4底部/5顶部), color_rgb: u32, font_px: f32, measured_width: f32, weight: u8 }` 批量加载与按 `start_ms` 排序；视口参数 `(width, height, line_height, top_margin, area_ratio, density_limit, speed_scale)`。
   - **每帧步进（`lan_danmaku_step(engine, playhead_ms, out_items, max_items) -> usize`）**：
     - 滚动弹幕碰撞判定同时校验「前一条尾端已进入屏幕右侧安全间距」且「新弹幕追击速度在离屏前不会追上前一条尾端」；
     - 顶部/底部固定弹幕按轨道占用截止时间分配，超密度阈值时按 `weight` 优先丢弃低权重弹幕；
     - 输出紧凑平铺结构体 `LanDanmakuPlacement { id: u64, x: f32, y: f32, width: f32, height: f32, color_rgb: u32, alpha: f32, mode: u8 }`，Makepad UI 线程零分配直接绘制。
2. **防挡蒙版解析与位图栅格化（`mask_parser.zig`）**
   - 兼容 B 站两种防挡格式：
     - `.webmask`（审计自 BiliPai `WebMaskParser.kt`）：校验 `MASK` 4 字节魔数 + 16B 大端头（`version=1`）+ `count * 16B` 分段索引（上限 `MAX_CHUNK_COUNT = 20_000`）-> 对命中时间窗的分块执行有界 GZIP 解压（上限 `16MB`）-> 解析 `12B` 帧头（`data_len / reserved / time_ms`）-> 解码 raw SVG 或 `data:image/svg+xml;base64,` 中的路径/几何轮廓并做扫描线栅格化（并按 B 站 CSS `mask-image` 语义反演得到人物遮挡区域）；
     - `.mobmask`：校验 `MASK` 1bpp 移动端位图帧并直接展开到目标分辨率 `R8` Alpha 缓冲（典型 `160×90` 或 `320×180`）。
   - 输出定长 `u8` 单通道遮罩像素缓冲，由 Makepad GPU Shader 在弹幕绘制 Pass 采样做像素级柔边避让（`alpha *= 1.0 - mask_sample`）。
3. **直播 WebSocket 二进制封包解包（`live_codec.zig`）**
   - 100% 对齐审计自 BiliPai `DanmakuProtocol.kt` 的协议与安全上限：
     - 16B Big-Endian 包头：`total_len: u32`, `head_len: u16 (16)`, `proto_ver: u16 (0=JSON, 1=Heartbeat/Popularity, 2=Zlib, 3=Brotli)`, `op: u32 (2=HB, 3=HB_REPLY, 5=MSG, 7=AUTH, 8=AUTH_REPLY)`, `seq: u32`；
     - 安全防御上限：单帧输入 `<= 2MB`，单次解压总输出 `<= 8MB`，单包体 `<= 256KB`，单帧最多解出 `4096` 个子包，最大递归解压深度 `2`；损坏子包跳过而不丢弃同帧合法兄弟包；
     - 提供 `lan_live_encode(...)`（生成认证包/心跳包）与 `lan_live_decode(...)`（返回零拷贝引用切片集合到调用方 arena 或由 `lan_live_packet_list_free` 释放）。
4. **媒体分片有界环形缓冲（`ring_buffer.zig`）**
   - 固定容量无碎片环形字节缓冲区（默认每流 8–16MB，可配置），支持按逻辑流偏移量（`stream_offset: u64`）写入/读取、HTTP Range 命中复用、Seek 快速清空重置以及高/低水位查询（驱动上游 `bili-core` 并发预取暂停与恢复）。

---

## 7. 移动端播放与本地 Loopback 代理架构（方案 1 细化）

### 7.1 播放取流决策链路（参考 BiliPai `PlaybackStreamDataSource.kt` & `ApiClient.kt`）
1. 解析视频详情 `/x/web-interface/view` 获取 `cid`、分P列表、合集与分辨率方向（横屏/竖屏）；
2. 若配置了独立播放账号（`AccountPurpose::Playback`），取流请求路由至该账号的隔离会话；
3. 优先请求 DASH 流：
   - 拥有 `android_hd` / `android` / `tv` `access_token` 时优先调签名 `GET /x/player/playurl`（`fnval=20432`, `fourk=1`）；
   - Web Cookie 路径走 WBI 签名 `GET /x/player/wbi/playurl`（携带专用 `Dart/3.6` + `x-bili-aurora-eid` 头，**不注入 `dm_img_*` 指纹参数**）；
   - 遭遇 `-351` 风控时自动切换 `guest_client` 只读降级；极端情况回退 `durl` 单流 MP4。
4. 流选择策略：按用户画质/编码偏好（H.264 / HEVC / AV1）与平台硬解能力择优挑选视频轨与音频轨，同时保留备用 CDN URL（`backup_url`）供代理自动切换。

### 7.2 本地 Loopback 代理（`bili-core/src/media/proxy.rs`）
- 绑定 `127.0.0.1:0`（操作系统分配随机空闲端口），所有路径携带进程级 128-bit 随机路径令牌 `/s/<token>/...`，拒绝非本机或无令牌访问；
- 支持 HTTP `Range` 请求与 `206 Partial Content`，上游由 `reqwest` 自动附加 `Referer: https://www.bilibili.com`、`User-Agent` 并优先命中本地离线缓存文件，其次读写 `zig-core` 的 `MediaRingBuffer` 做并发分块预读；
- **iOS 出口（`NativeVideoBackend` -> `AVPlayer` 原生硬解，Phase 3 完整落地）**：
  - 暴露 `/s/<token>/<stream_id>/master.m3u8`、`video.m3u8`、`audio.m3u8`；
  - 读取 DASH `initialization`（`init_range`）与 `sidx`（Segment Index Box）字节偏移表，生成符合 Apple HLS fMP4 规范的 `#EXT-X-VERSION:7` + `#EXT-X-MAP:URI="..."` + `#EXT-X-BYTERANGE` 索引，视频轨与 `#EXT-X-MEDIA:TYPE=AUDIO` 独立音频轨均指向本地代理分片路由，实现零转码 4K/60fps/HDR 硬解与原生倍速。
- **Android 出口（分阶双后端，`PlaybackBackend` Trait 零废弃代码，已确认 1A）**：
  - **Phase 3（`NativeVideoBackend`，永久兜底后端）**：本地代理透传鉴权请求头与离线缓存命中，提供 `durl` 渐进 MP4 流（支持最高 1080P、精准 Seek 与原生 `PlaybackParams` 变调补偿倍速）直喂 Makepad `Video`（`MediaPlayer` -> `SurfaceTexture` OES 纹理），优先确保播放 UI、手势、Zig 120fps 弹幕与防挡蒙版全链路零故障；该后端永久保留用于老视频无 DASH、`-351` 游客降级及机型硬解回退。
  - **Phase 4（`AndroidNdkDashBackend`，主力高性能 DASH 后端）**：在同一个 `PlaybackBackend` Trait 下新增纯 NDK 管线（`libmediandk.so` 的 `AMediaDataSource + AMediaExtractor + AMediaCodec`，零外部动态库、零 Gradle），双路读取 `zig-core` `MediaRingBuffer` 中的分离 video/audio `.m4s`，视频帧零拷贝解码至 Makepad 已内置的 `OesDecodeSurface.java`（`GL_TEXTURE_EXTERNAL_OES`），音频经 `AMediaCodec` 解码后送 `AAudio` 低延迟输出并由音频主时钟同步视频帧，全面解锁 4K/60fps/HEVC/AV1/Hi-Res，且支持在设置页一键切回 `NativeVideoBackend` 排错。
- **直播流出口（Phase 4，已确认 HLS 代理路线）**：
  - 本地代理接入 B 站直播 `/xlive/web-room/v2/index/getRoomPlayInfo`（优先请求 `protocol=1` HLS 协议的 `fmp4`/`ts` 流），重写 `.m3u8` 内分片 URL 指向 `/s/<token>/live/...` 并附带 `Referer: https://live.bilibili.com/<room_id>`，直接喂给双端 `NativeVideoBackend`（无需 FLV 解复用转封装）。

### 7.3 移动端播放交互与手势状态机
- **单指手势分区（自定义 `PlayerGestureOverlay` 承接 `Hit::FingerDown / Move / Up / LongPress`）**：
  - 左半屏上下滑：调节屏幕亮度（通过平台桥接调用 iOS `UIScreen.brightness` / Android `WindowManager.LayoutParams.screenBrightness`）；
  - 右半屏上下滑：调节系统/播放器音量；
  - 任意区域左右滑：预览与调节播放进度（显示大号时间差与缩略图预览，松手生效）；
  - 任意区域长按（≥350ms）：进入 `2.0x`（可设为 `3.0x`）临时倍速并顶部弹出胶囊提示，松手立即恢复原速；
  - 单击：显隐播放 HUD（5 秒无操作自动淡出）；双击：播放/暂停（或左右边缘双击快退/快进 10 秒，可配置）。
- **形态切换**：吸顶 16:9 竖屏播放器 ↔ 横屏沉浸全屏（响应旋转或按钮，隐藏底栏并吸收左右安全区）↔ 向下拖曳收缩为底栏上方 `56pt` 迷你播控条（播放封面 + 标题 + 播放/暂停 + 关闭，切换 Tab 不中断播放）。

---

## 8. 移动端 UI 架构与 Design Token 系统（`frontend-design` + `makepad-2.0-theme`）

### 8.1 视觉方向与两轮设计自审（Two-Pass Critique）
- **第一轮初稿自审（已淘汰）**：最初设想过 `#0B0B0D` 纯黑配朱红 `#E5483A`、暖米色 `#F4F1EA` 浅底、等宽数字标签与 `A · B · C` 中点拼接——复核 `frontend-design` 准则后发现四项全部踩中当前 AI 生成界面高频套路（暖米色+陶土/朱红、纯黑+单朱红、小号等宽数据、中点拼接）。
- **第二轮定稿方向 —— 「岚境 · 光学暗房与冷银白纸」（Optical Darkroom & Cool Silver Print）**：
  - **为什么契合主题**：手机看视频时，界面应像专业审片暗房的哑光操作台——用微妙的冷蓝灰深墨分层承托画面而非死黑，用「**岚青 Cerulean Beam**」致敬山岚清光、放映机光束与 B 站小电视蓝的社区基因，完全不与视频画面里最常见的肤色/暖光冲突；浅色主题采用冷调光学白纸，清晰克制、不泛黄、零卡片阴影。
  - **唯一高光投入处**：**无缝吸顶/全屏/迷你化播放舞台 + 120fps 纯 GPU 弹幕防挡合成层**；其余界面元素全部退居秩序与留白之后。

### 8.2 深浅双主题 Design Token 表（落盘为 `mod.themes.lan_dark` & `mod.themes.lan_light`）

> **Makepad 2.0 语法合规约束**：Splash 中凡含字母 `e`/`E` 的十六进制色值**必须加 `#x` 前缀**（如 `#x00A8E8`），下表同时给出标准 Hex 与 Splash 字面量。

| Token 名（`theme.*`） | 用途 | 暗色 `lan_dark`（默认） | 暗色 Splash 字面量 | 浅色 `lan_light` | 浅色 Splash 字面量 |
|----------------------|------|-------------------------|--------------------|-------------------|--------------------|
| `color_bg_app` | 页面根画布底色 | `#0D1014` | `#0D1014` | `#F7F9FC` | `#F7F9FC` |
| `color_bg_surface` | 顶栏、底栏、抽屉与主内容面 | `#151A21` | `#151A21` | `#FFFFFF` | `#FFFFFF` |
| `color_bg_elevated` | 芯片、搜索框、次级控件面 | `#1D242E` | `#x1D242E` | `#EDF1F6` | `#xEDF1F6` |
| `color_bg_scrim` | 弹窗遮罩 / 播放 HUD 压暗 | `#000000A6` | `#000000A6` | `#0F172A73` | `#0F172A73` |
| `color_divider` | 1px 结构分割线（替代卡片阴影） | `#262F3B` | `#262F3B` | `#DCE3EC` | `#xDCE3EC` |
| `color_text_primary` | 主标题与正文（≥12:1 对比度） | `#F1F5F9` | `#F1F5F9` | `#0F172A` | `#0F172A` |
| `color_text_secondary` | UP 主名、频道名、摘要 | `#94A3B8` | `#94A3B8` | `#475569` | `#475569` |
| `color_text_muted` | 播放量、时间、占位提示 | `#64748B` | `#64748B` | `#7B8A9E` | `#x7B8A9E` |
| `color_accent` | 核心主色「岚青」（激活态/进度条/主按钮） | `#00A8E8` | `#x00A8E8` | `#007EB6` | `#x007EB6` |
| `color_accent_press` | 主色按压反馈 | `#0089C2` | `#0089C2` | `#006594` | `#006594` |
| `color_accent_subtle` | 激活胶囊极浅底 | `#00A8E820` | `#x00A8E820` | `#007EB61A` | `#x007EB61A` |
| `color_live` | 直播中脉动点 / 未读红点 / 三连点赞 | `#F2496A` | `#F2496A` | `#D92B50` | `#D92B50` |
| `color_coin` | 投币 / 大会员专属徽标 | `#F5A623` | `#F5A623` | `#C97A00` | `#C97A00` |
| `color_success` | 扫码已确认 / 缓存完成 | `#22C55E` | `#x22C55E` | `#15803D` | `#15803D` |
| `color_danger` | 错误提示 / 危险操作 | `#EF4444` | `#xEF4444` | `#DC2626` | `#DC2626` |
| `color_badge_bg` | 封面角标半透黑底（时长/分辨率） | `#090C10CC` | `#090C10CC` | `#090C10CC` | `#090C10CC` |

### 8.3 排版、比例、圆角层级、触控与动效 Token

1. **排版体系（无衬线现代黑体，禁止小号等宽字体与全大写眉标）**：
   - **字体加载策略（架构师代决）**：拉丁与数字使用轻量 `IBM Plex Sans`；中文及日文假名/汉字（保障番剧标题与 ACG 弹幕零缺字豆腐块且不膨胀包体）采用**运行时加载 OS 系统无衬线中文字体**——iOS 优先读取系统 `PingFang SC`（及日文回退），Android 优先探测 `/system/fonts/NotoSansCJK-Regular.ttc` / `DroidSansFallback.ttf` 注入 Makepad 字体回退链（0 MB 包体增量），极端精简 ROM 找不到系统字体时优雅回退到 Makepad 内置 CJK 字体。
   - `font_size_hero` = `18.0`（Bold，行高 `1.30`，页面顶栏标题 / 播放页视频主标题）
   - `font_size_title` = `15.5`（Bold，行高 `1.32`，单列视频标题 / 区块标题，最多 2 行截断）
   - `font_size_card` = `13.5`（SemiBold/Regular，行高 `1.35`，双列视频标题 / 评论正文）
   - `font_size_meta` = `12.0`（Medium/Regular，行高 `1.20`，UP 主名、统计数值、胶囊标签、底栏文字）
   - `font_size_micro` = `10.5`（Bold，行高 `1.10`，时长角标、LIVE 徽标、红点数字）
   - **元数据呈现规范**：禁止使用 `UP主 · 12万播放 · 2小时前` 这类中点拼接串；改用清晰间距（`8pt`）与小号线性图标+数字组合（如 `[▶ 12.4万]  [💬 842]  2小时前`）。
2. **封面比例与信息密度**：
   - **单列影院流（YT 风格，可一键切换）**：16:9 满宽无边距（Full-bleed，左右 `0pt` 边距，封面圆角 `0pt`），下方左右 `14pt` 内边距放 `36pt` 圆形 UP 头像 + 2 行标题 + 精简数据行 + `44pt` 更多操作按钮；项间以 `1px color_divider` + `12pt` 留白分隔，零卡片阴影。
   - **双列高密流（B 站经典，默认/可切）**：左右页面边距 `10pt`，列间距 `8pt`，每列 16:10 封面（圆角 `6.0pt`，右下角 `3.0pt` 时长角标，左下角播放/弹幕数），下方 `8pt` 内边距放 2 行标题 + UP 名，无外框阴影，仅在暗/浅面间做极轻微底色区分。
   - **番剧海报**：3:4 竖版封面（圆角 `6.0pt`）。
3. **差异化圆角层级（杜绝全局统一圆角）**：
   - `radius_media_full = 0.0`（吸顶播放器、单列满宽封面）
   - `radius_badge = 3.0`（时长/画质/LIVE 角标）
   - `radius_media_grid = 6.0`（双列封面、横向推荐缩略图、二维码框）
   - `radius_sheet = 16.0`（底部抽屉仅顶部两角：`RoundedAllView` `vec4(16.0, 16.0, 0.0, 0.0)`）
   - `radius_pill = h * 0.5`（搜索栏、频道过滤胶囊、主操作按钮，使用 Makepad 安全 Capsule SDF 着色器避免 `sdf.box` 菱形失真）
4. **间距与触控安全基线**：
   - `space_1 = 4.0`, `space_2 = 8.0`, `space_3 = 12.0`, `space_4 = 16.0`, `space_5 = 24.0`
   - 所有可点击控件最小触控热区 **`44.0 × 44.0 pt`**（底栏高度 `52pt + safe_area_insets.bottom`，顶栏内容区 `48pt + safe_area_insets.top`，迷你播控条 `56pt`）。
5. **克制 GPU 微动效曲线（Makepad `Animator`）**：
   - 不做滚动列表卡片入场淡入上滑动画；所有动效仅响应用户操作：
     - 触控按压：`Forward { duration: 0.08 }`, `ease: OutQuad`
     - 频道胶囊 / Tab 激活指示：`Forward { duration: 0.18 }`, `ease: OutCubic`
     - 底部抽屉 / 迷你播放器收起展开：`Forward { duration: 0.24 }`, `ease: OutQuart`
     - 播放 HUD 显隐：`Forward { duration: 0.20 }`, `ease: InOutSine`
6. **Makepad 2.0 渲染合规铁律**：
   - 每个非定高容器必须显式写 `height: Fit`（防止 0px 塌陷）；
   - 根容器必须写 `width: Fill`；
   - 任何带 `show_bg: true` 且含文本子节点的容器必须写 `new_batch: true`；
   - 所有长列表（首页、动态、搜索结果、直播列表、评论、历史、收藏）一律使用 `PortalList` 虚拟列表；
   - `Label` 不支持 `Animator`，需要交互动画的文本必须由父 `View` 驱动。

### 8.4 核心移动端页面线框图（ASCII Wireframes）

#### 1) 首页壳（双列模式 / 一键切换单列 YT 影院流）
```text
┌────────────────────────────────────┐  <- safe_area.top (Dynamic Island/Notch)
│ 岚      [ 🔍 搜索视频、番剧或 UP ]  👤│  <- 48pt 顶栏（头像点击快切账号）
├────────────────────────────────────┤
│ [推荐]  热门  排行  分区  番剧   ⊞ │  <- 40pt 横向滚动胶囊 + 单/双列切换(44pt)
├────────────────────────────────────┤
│ ┌──────────────┐  ┌──────────────┐ │
│ │ 16:10 封面   │  │ 16:10 封面   │ │  <- PortalList（双列/单列可切）
│ │ ▶12万  08:42 │  │ ▶8.1万 14:20 │ │     单列模式为 16:9 满宽 0pt 圆角
│ └──────────────┘  └──────────────┘ │
│ 视频标题最多显示  视频标题最多显示 │
│ 两行并清晰截断    两行并清晰截断   │
│ UP 主名           UP 主名          │
│ ────────────────────────────────── │
│ ┌────────────────────────────────┐ │  <- 56pt 迷你播控条（仅后台播放时浮现）
│ │[缩略] 当前播放视频标题...  ▶  ✕ │ │
│ └────────────────────────────────┘ │
├────────────────────────────────────┤
│   首页      动态      直播     我的 │  <- 52pt 底栏（4项，每项宽≥80pt 高44pt+）
└────────────────────────────────────┘  <- safe_area.bottom (Home Indicator)
```

#### 2) 视频详情与吸顶播放器（吸收 YT 吸顶+评论预览+抽屉动线，保留 B 站三连/弹幕/分P）
```text
┌────────────────────────────────────┐  <- safe_area.top（深色沉浸）
│◀         [弹幕开] [1080P] [⚙] [⛶] │
│        16:9 吸顶 GPU 视频画布       │  <- Zig 弹幕 + 防挡蒙版同画布合成
│  (左滑亮度 / 右滑音量 / 长按 2x)    │
│ ━━━━━━━━━●──────────────── 04:12   │
├────────────────────────────────────┤
│ 视频完整标题（可点击展开简介与标签）│  <- PortalList 滚动区
│ ▶ 42.6万  💬 3,210  2026-12-06     │
│ [👤 UP主头像 名称  128万粉]  [+关注]│
│ ────────────────────────────────── │
│  [👍 1.8万] [🪙 6200] [⭐ 9100] [↗] │  <- 44pt 触控热区，高对比胶囊
│  [分P / 合集 (共12集) >]            │  <- 仅多P/合集显示
│ ────────────────────────────────── │
│ ┌────────────────────────────────┐ │
│ │ 评论 1,208 条              展开 │ │  <- YT 风格单行热门评论预览卡
│ │ [头像] 最高赞热评摘要一行预览...│ │     点击拉起底部 70% 评论抽屉
│ └────────────────────────────────┘ │
│ ── 相关推荐 ─────────────────────── │
│ [16:9缩略] 相关视频标题两行...      │
└────────────────────────────────────┘
```

#### 3) 登录页（TV-HD 扫码主力 + Cookie 导入 + 多账号隔离入口）
```text
┌────────────────────────────────────┐  <- safe_area.top
│ ✕               登录「岚」          │
├────────────────────────────────────┤
│     [ 扫码登录 ]    [ Cookie 导入 ] │  <- 顶部轻分段（后续 Phase 4 扩短信/密码）
│                                    │
│         ┌────────────────┐         │
│         │  GPU 矢量高清   │         │  <- 纯 GPU 绘制二维码（220×220pt）
│         │    QR 矩阵     │         │     无需 PNG 编解码，支持暗/浅高反差白底框
│         └────────────────┘         │
│    请使用哔哩哔哩 App 扫码授权      │
│    状态：等待扫码...   [ 刷新二维码 ]│
│                                    │
│   登录后自动获取高画质 access_token │
│   凭据经系统安全存储加密隔离保存    │
└────────────────────────────────────┘
```

#### 4) 「我的」与「关于」页
- **「我的」**：顶部账号卡片（点击展开多账号列表 + 「添加账号」+ 「用途路由设置：推荐/历史/取流独立指派」）-> 2×2 快捷入口（历史记录 / 我的收藏 / 稍后再看 / 离线缓存）-> 消息中心（带未读数）-> 设置与关于入口。
- **「关于」**（用户明确要求包含项目地址）：
  - 「岚」（Lan）应用图标与版本号（含 CI Commit Short SHA）；
  - **项目仓库地址**：展示由 `LAN_REPO_URL` 注入的本项目 GitHub 地址，支持一键复制与调起系统浏览器打开；
  - **开源协议与致谢**：声明本项目遵循 **GNU GPL v3.0** 协议，并明确标注业务与鉴权逻辑参考自 `https://github.com/jay3-yy/BiliPai`（GPL-3.0）及所依赖核心开源组件（Makepad、Zig、brotli-dec）。

---

## 9. 全 CI/CD 构建、测试与验证流水线（本机零编译）

遵守最高约束：**本机严禁编译或安装工具链**，所有构建与验收均由 GitHub Actions 完成，并将 CI 流水线**前置到 Phase 1** 随骨架一同提交：

### 9.1 `ci.yml`（每次 Push / PR 触发）
1. **`zig-and-rust-tests`（`ubuntu-latest`）**：
   - 安装固定版本 Zig（`0.14.1`）与 `rust-toolchain.toml` 指定的 Rust；
   - `zig build test`（在 `zig-core/` 下运行弹幕引擎、蒙版解析、直播编解码含 Zlib+Brotli、环形缓冲全套单测）；
   - `cargo test --workspace --exclude lan-app`（跑 `lan-zig-ffi` FFI 集成测试 + `bili-core` 签名/WBI/TV-HD扫码/Cookie导入/多账号隔离/代理 Mock 测试）；
   - `cargo clippy --workspace --exclude lan-app -- -D warnings`。
2. **`zig-mobile-cross-check`（`ubuntu-latest`）**：
   - 验证 `zig-core` 交叉编译产出的 `aarch64-linux-android`、`aarch64-apple-ios`、`aarch64-apple-ios-sim` 静态库全部零报错且无未定义动态符号（`llvm-nm` / `zig` 校验）。
3. **`build-android-apk`（`ubuntu-latest`）**：
   - 安装 Rust Android target（`aarch64-linux-android`）、Zig 与 `cargo-makepad`（固定与 Makepad `main` 同步的 commit `15cf31c3a0f67f762acf7c382b8322554b6415d3`）；
   - `cargo makepad android --abi=aarch64 install-toolchain`；
   - `cargo-makepad` 自动加载 `crates/lan-app/resources/android/AndroidManifest.xml.template` 与 `res/xml/network_security_config.xml`（严格限定仅 `127.0.0.1`/`localhost` 明文）；
   - 注入 `LAN_REPO_URL="${{ github.server_url }}/${{ github.repository }}"`；
   - 执行 `cargo makepad android --abi=aarch64 --no-icon build -p lan-app --release`（包名 `io.github.lan.mobile` 与应用名 `岚` 读取自 `Cargo.toml` `[package.metadata.packager]`，Phase 4 补齐图标后移除 `--no-icon`），上传 APK Artifact。
4. **`build-ios-ipa`（`macos-latest`）**：
   - 安装 Rust iOS targets（`aarch64-apple-ios`, `aarch64-apple-ios-sim`）、Zig 与 `cargo-makepad`；
   - `cargo makepad apple ios install-toolchain`；
   - 注入 `LAN_REPO_URL` 与 `IPHONEOS_DEPLOYMENT_TARGET=15.0`；
   - 执行 `cargo makepad apple ios --org=io.github.lan --app=mobile build -p lan-app --release` 校验 `Info.plist` 合并与模拟器 `.app` 组装，再执行 `cargo build --target aarch64-apple-ios --release -p lan-app` 并通过 `scripts/package-ios-ipa.sh` 生成**真机 ARM64 未签名可侧载 `.ipa`**（`Payload/lan-app.app` 压缩，适配 AltStore / SideStore / TrollStore；配置 Apple Secrets 时走正式签发 `.ipa`），上传 iOS Artifact。

### 9.2 `release.yml`（推送 `v*` Tag 触发，已确认产物范围）
- 面向开源分发（GPL-3.0 不上架 App Store，不额外维护 Google Play `.aab`）：
  - Android：产出正式签名 Release `.apk`（若未配置 Keystore Secret 则使用临时发布签名并标明）；
  - iOS：产出侧载未签名 `.ipa`（若配置 Apple `.p12` + Provisioning Profile Secrets 则同时产出签名 `.ipa`）；
  - 自动附带 `SHA256SUMS.txt` 与 GPL-3.0 声明发布到 GitHub Releases。

### 9.3 里程碑验收纪律（配合 `verification-before-completion`）
- 因本机不编译，每个 Phase 交付时必须推送至 GitHub 触发对应 Workflow，并**检查真实 GitHub Actions 运行日志与绿色通过状态**后方可宣称该阶段完成；若尚未配置远端仓库，则会如实说明代码已就绪并列出完整单行推送与 CI 检查命令，绝不伪造“构建通过”。

---

## 10. 分阶段实施路线图（供获批后 `writing-plans` 细化）

- **Phase 1（Workspace 骨架 + `zig-core` FFI + `bili-core` 鉴权 TDD 闭环 + CI 跑通）**
  - 建立 GPL-3.0 许可、Workspace、`.github/workflows/ci.yml`；
  - 实现 `zig-core` 四大子系统最小完备版 + `zig build test` + `lan-zig-ffi` 安全封装；
  - 用 TDD 实现 `bili-core` 的 `AppSign`、`WBI`（GenWebTicket + Nav 回退）、TV-HD 扫码登录、Cookie 导入、`SessionStore` Trait、多账号隔离与用途路由（全部带本地 Mock HTTP 测试）；
  - CI 跑通 `zig build test`、`cargo test`、`zig` 三端交叉编译及 `lan-app` 最小手机壳双端冒烟构建。
- **Phase 2（Makepad 2.0 新 UI 主题、手机导航壳、登录页、首页流与关于页）**
  - 落地 `mod.themes.lan_dark` / `lan_light` 完整 Design Token；
  - 实现安全区适配、4 Tab 底栏、顶栏搜索与账号头像、设置与**关于页（含 `LAN_REPO_URL` 与 GPL-3.0/BiliPai 致谢）**；
  - 实现登录页（纯 GPU QR 矩阵渲染 + 2s 轮询状态机 + Cookie 导入验证）；
  - 实现基于 `PortalList` 的首页推荐/热门/排行榜/分区流（支持单列 YT 影院模式 ↔ 双列 B 站模式切换 + 下拉刷新 + 封面异步加载缓存）及基础视频搜索。
- **Phase 3（移动端沉浸播放器、Loopback 代理、手势控制、评论区与 Zig GPU 弹幕层）**
  - 实现 `bili-core` DASH/durl 取流 + Loopback 代理 + `zig-core` 环形缓冲 + `PlaybackBackend` Trait 下的 `NativeVideoBackend`（iOS 完整 fMP4-HLS 4K/HDR 硬解 + Android 稳定 `durl` 渐进流最高 1080P 精准 Seek/倍速）；
  - 实现吸顶 16:9 播放器 ↔ 全屏横竖屏 ↔ 迷你播控条 + 单指亮度/音量/进度/长按倍速手势；
  - 实现 `zig-core` 驱动的 120fps GPU 弹幕渲染层 + `.webmask`/`.mobmask` 实时防挡蒙版合成 + 发送弹幕；
  - 实现视频详情（分P/合集/三连/相关推荐）与底部抽屉式楼中楼评论区（含虚拟键盘避让）。
- **Phase 4（Android NDK DASH 硬解 + BiliPai 核心功能补齐 + 原生系统集成 + 双端 Release CI）**
  - 在 `PlaybackBackend` Trait 下新增零 Gradle 的 `AndroidNdkDashBackend`（`AMediaExtractor + AMediaCodec -> OesDecodeSurface + AAudio`），解锁 Android 端 4K/60fps/HEVC/AV1/Hi-Res DASH 并保留一键回退 `NativeVideoBackend` 开关；
  - 补齐动态流、直播分区/直播间（HLS 本地代理播放 + Zig 直播 WS 弹幕）、番剧 PGC、竖屏 Story、UP 主空间、历史/收藏/稍后再看、**应用内前台离线 DASH 缓存**、消息中心、多账号用途路由管理界面与短信/密码登录；
  - 补齐系统级集成：**后台音频锁屏/控制中心播控**（iOS `AVAudioSession` + `MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`；Android 前台服务 + `MediaSession`）与**生物识别隐私锁**（Face ID/指纹 + 本地 PIN 兜底 + 后台防窥）；
  - 完善 iOS（`Info.plist`、ATS 本地回环例外、AppIcon）与 Android（`network_security_config.xml`、KeyStore JNI、自适应图标）工程配置及 `release.yml` 双端 Release（APK + 侧载/签名 IPA）流水线。

---

## 11. 架构师代决的技术项汇总（已随设计获批）
1. **上游 Makepad 策略**：Rust 侧锁定上游 `makepad/makepad` `main` 精确 Commit `15cf31c3a0f67f762acf7c382b8322554b6415d3` 不做 Fork；iOS 用原生 `package.metadata.makepad.ios.info_plist` 合并，真机侧载包由 `scripts/package-ios-ipa.sh` 封装；Android 直接利用上游原生的 `resources/android/AndroidManifest.xml.template` 与 `resources/android/res/xml/network_security_config.xml`，全程零 Gradle、零补丁脚本。
2. **最低系统版本与默认包标识**：Android `minSdk = 26` / `targetSdk = 35`（16KB 页对齐），iOS `15.0`；默认应用 ID 为 `io.github.lan.mobile`（CI 可覆盖）。
3. **iOS 无签名侧载 Keychain 降级**：`IosKeychainSessionStore` 优先走 `Security.framework`，仅在无签名侧载触发 `errSecMissingEntitlement (-34018)` 时自动降级到沙盒独占 AES-256-GCM 加密仓并在设置页标明状态。
4. **无衬线中文字体加载**：优先运行时读取 iOS `PingFang SC` / Android `NotoSansCJK`（0 MB 包体膨胀 + 完整中日字形覆盖），找不到系统字体时优雅回退到 Makepad 内置字体。

---

## 12. 留给实施者（Builder）自行决定的实现细节
- `bili-core` 内部 HTTP 并发连接数、图片内存 LRU 缓存精确容量上限（建议按移动端 64–128MB 预算自定）；
- `qrcode` 矩阵生成选用轻量纯 Rust crate（如 `qrcode` / `fast_qr`）的具体版本号；
- SVG 线性图标的具体 path 数据与资源切分组织方式；
- `zig-core` 内部 arena 初始预分配大小（只要满足单帧零堆抖动与上述安全上限即可）；
- 离线缓存元数据本地索引使用轻量 JSON 索引还是 SQLite（无外置动态库，若选 SQLite 需纯静态或改用原子 JSON/Bincode 文件）。
