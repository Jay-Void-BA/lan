# 岚（Lan）

基于 Rust + Zig + Makepad 2.0 的跨平台哔哩哔哩客户端，采用 OLED 纯黑 Metro 设计语言，零 WebView、零 Gradle。

## 架构

Cargo 工作区包含四个 Rust crate，外加独立的 Zig 引擎：

| 模块 | 职责 |
| --- | --- |
| `crates/bili-core` | 哔哩哔哩接口层：WBI 双通道签名、登录、多账号隔离、会话与设置，纯异步 Rust |
| `crates/lan-zig-ffi` + `zig-core` | `zig-core` 编译为静态库 `libzig_core.a`（弹幕、遮罩、直播编解码、环形缓冲），`lan-zig-ffi` 通过 `build.rs` 交叉编译并提供安全 RAII 桥接 |
| `crates/lan-plugin-host` | Slice 6 BiliPai BPX 插件宿主：BPX v1 声明式包与 BPX v2 脚本包，默认纯 Rust、零 JS 引擎，`quickjs` 为可选特性 |
| `crates/lan-app` | Makepad 2.0 移动外壳，负责 UI 与原生硬解桥接 |

默认构建不引入 JS 引擎与 C 依赖，可在 Linux、`aarch64-linux-android`（NDK r28b）与 `aarch64-ios` 上纯 Rust 交叉编译。

## 登录方式（BiliPai 六法，Option B，零 WebView）

全部六种登录流程均原生实现，无需 WebView：

1. Android-HD 二维码（默认，解锁 4K/HDR/1080P60）
2. Web 二维码（兜底）
3. 官方 TV 扫码授权（本机授权另一台设备）
4. Cookie 导入（校验 `x/web-interface/nav`）
5. 加密设备迁移二维码（会话与可选设置、插件内容，AES-256-GCM）
6. 短信 + RSA 密码（Geetest 挑战由用户在可见界面完成，绝不自动绕过；密码路径在 `status = 2` 时进入安全中心风险流程）

短信与密码在 `bili-core` 中是两条独立流程，归并为用户可见的第六种登录方式。二维码由纯 Rust `qr_matrix.rs` 原生绘制。

## 界面与交互

- **精简设置 + 常驻开发者**：设置入口严格位于 `我的` → `设置`；顶层为 `外观与动效`、`播放习惯`、`弹幕显示`、`下载与缓存`、`账号与隐私`、`插件中心`、`帮助与关于`、`开发者` 八项，`开发者` 常驻底部，所有工程类开关集中于此。
- **Option B 直播小视频条**：关闭播放器后默认收为全屏安全区铺满的底部直播小视频条，含实时预览、标题、`#1BA1E2` 顶部进度细线、播放/暂停与明确的关闭按钮；点击预览或标题可经可打断的 3D 转场恢复完整播放器。

## 构建与验证

本地零编译，所有构建与验证在远端完成，分两条轨道：

- **Colab**：在持久化 Colab `T4 HIGHMEM` 上执行测试、真实 Android APK 构建与 UI 截图预览。
- **CNB 优先双轨 CI**：`.cnb.yml` 提供 ARM64 开发池/构建池与 x86_64 Android 手动触发任务；`.github/workflows/cnb-first-dispatch.yml` 负责 CNB 优先、配额不足或门控关闭时回退 GitHub Actions；`.github/workflows/sync-to-cnb.yml` 仅镜像分支与标签。

Rust 回归使用 `cargo test --workspace --exclude lan-app` 与 `cargo clippy --workspace --exclude lan-app --all-targets -- -D warnings`，覆盖 `lan-plugin-host`；同时执行 `zig build test` 与 SDK-free 交叉编译静态库符号审计。Android APK 构建在 `Cargo.lock` 缺失时按需生成，构建后的工作区卫生阶段清理未跟踪产物，保持 `git status --porcelain` 为空。

## 许可

本项目基于 GPL-3.0 发布。第三方组件与参考来源见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。