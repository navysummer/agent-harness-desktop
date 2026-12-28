# 跨平台 / 跨架构支持矩阵

> 目标矩阵见 [ui-spec.md](ui-spec.md) §0.3（12 组合中 9 个可构建）。
> 本文列出**每个功能**在各平台的实现方式与降级行为，新增功能必须在这里登记。

## 1. 平台底座

| 能力 | Windows | macOS | Linux |
|---|---|---|---|
| 窗口/渲染 | winit + FemtoVG | winit + FemtoVG | winit + FemtoVG |
| 应用图标 | 安装器 + 快捷方式（`app.ico`） | `.app` 包（`AppIcon.icns`） | `.desktop` + hicolor PNG |
| 发布包 | NSIS 安装包（x64 / arm64）+ 裸二进制 | `.app` zip + dmg（x64 / arm64） | deb + rpm（x64 / arm64 / armv7）+ AppImage（x64）+ 裸二进制 |
| 托盘图标 | ✅ 通知区域（`tray-*.png` + 菜单/左键唤回） | ✅ 菜单栏（模板图 `tray-template-*`，随系统深浅色） | ❌ 需 GTK/libappindicator（见 §3） |
| 密钥存储 | Credential Manager | Keychain | Secret Service |
| 打开文件夹 | `explorer` | `open` | `xdg-open` |
| 打开链接 | `cmd /C start` | `open` | `xdg-open` |
| 进程探测 | 1.5s 超时 + 杀进程（ADR-0009） | 同左 | 同左 |
| 配置文件 | `%USERPROFILE%\.agent-harness-desktop` | `~/.agent-harness-desktop` | 同左 |

## 2. 功能

| 功能 | Win x86/x64/arm64 | macOS x64/arm64 | Linux x64/x86/arm64/armv7 | 说明 |
|---|---|---|---|---|
| 会话 / 流式渲染 / 工具卡片 | ✅ | ✅ | ✅ | 依赖内核 CLI 自身 |
| 文件浏览 / 编辑器 / 语法高亮 | ✅ | ✅ | ✅ | syntect 纯 Rust |
| Git 面板 | ✅ | ✅ | ✅ | git CLI 子进程（ADR-0004） |
| 运行历史 / 控制台 / 瀑布图 | ✅ | ✅ | ✅ | JSONL，无数据库 |
| 供应商 / 授权写入内核配置 | ✅ | ✅ | ✅ | 原子写 + `.bak`；密钥进钥匙串 |
| 主题包 / 桌宠包 / 资源市场 | ✅ | ✅ | ✅ | 纯数据 + 本地目录，离线可用 |
| 能力中心（按内核） | ✅ | ✅ | ✅ | 元数据表 + 官方入口链接 |
| 实时语音 / 语音输入 | ✅ | ✅ | ✅ | 配置 + 密钥 + 采集与实时识别（`capta` 纯 Rust，零 C 依赖） |
| 桌宠窗口 | ✅ | ✅ | ✅ | 可拖动、跟随会话状态；macOS 置顶（浮动层级），Windows/Linux 普通窗口 |
| 系统托盘 | ✅ | ✅ | ❌ | 菜单：显示主窗口 / 退出；见 §3 |
| 内核安装检测 | ✅ | ✅ | ✅ | arm32 上 Node 系内核"尽力而为" |
| 检查更新 | ✅ | ✅ | ✅ | 访问 GitHub Releases（rustls）；离线时给出失败原因，不阻塞界面 |
| 多内核并行编排（P2-13） | ✅ | ✅ | ✅ | 每任务一线程 + 可选 git worktree 隔离（git CLI）；跨内核并行 |
| 远程主机（配对 + 远程会话） | ✅ | ✅ | ✅ | 客户端 rustls；服务端 `--remote-serve` 纯 std HTTP，无 C 依赖 |

图例：✅ 可用 / ⏳ 资产与设计就绪、宿主待接 / ❌ 平台限制（有降级路径）。

## 3. 已知限制与降级

1. **托盘**：macOS 与 Windows 已实现（`crates/app/src/tray.rs`，`tray-icon` 0.26，
   在主线程、`app.run()` 之前创建；菜单"显示主窗口 / 退出"，左键唤回窗口）。
   Linux 需 GTK + libappindicator（C 依赖，破坏 armv7/arm64 交叉编译），因此不提供；
   降级：窗口从任务栏恢复，其余功能不受影响。
2. **实时语音 / 语音输入**：已接入采集与识别——`capta`（Linux PulseAudio 协议 / Windows WASAPI /
   macOS Core Audio，零 C 依赖）+ `tokio-tungstenite` 实时协议；macOS 需要麦克风权限
   （`.app` 声明 `NSMicrophoneUsageDescription`），Linux 需要 PulseAudio 或 pipewire-pulse；
   四个适配器均已接通。
3. **桌宠窗口**：已实现（`crates/app/src/pet_window.rs` + `ui/pet-window.slint`）——按资源包的
   精灵表裁帧播放（`source-clip-*`），气泡显示会话状态（空闲/思考中/工作中/…），可拖动、
   可关闭；关闭或删除当前包会隐藏。Slint 未暴露置顶属性，macOS 通过 AppKit 把窗口层级提到
   `NSFloatingWindowLevel`（`crates/app/src/platform.rs`，窗口注册后延迟重试）；Windows 的
   `FindWindowW + SetWindowPos` 变体因本机无法编译校验暂未启用，Linux 保持普通层级。
4. **armv7 Linux**：应用本体可构建运行；Node 系内核在该架构支持很弱（requirements §2.4）。
5. **远程主机**：服务端（`agent-harness --remote-serve`）只用 `std::net` 实现 HTTP/1.1，
   不引入异步运行时或 TLS 库；因此**本机服务不提供 HTTPS**（跨公网请放在反向代理后或走内网/VPN）。
   配对令牌经 keyring 保存，客户端与服务端都需显式携带（`Authorization: Bearer`）。
   客户端侧（配对、健康检查、会话列表、远端提示词）与三个平台无关。
6. **多内核并行编排**：worktree 隔离与分支合并依赖 `git worktree` / `git merge`（git CLI，ADR-0004）；
   非 git 仓库的项目仍可并行运行，只是该任务的隔离与合并会明确报错而不会静默降级。
7. **远程文件**：`/v1/files`、`/v1/file` 只处理 UTF-8 文本（上限 2 MiB，写入原子），
   `/v1/blob` 传输原始字节（base64，上限 8 MiB）。鉴权是配对令牌；目录白名单
   （`remote_roots` / `AH_REMOTE_ROOTS`，留空 = 不限制）是第二道闸，越界返回 403，
   同时约束 `/v1/prompt` / `/v1/sessions` 的 `cwd`，但**不限制内核进程自身的文件权限**，
   也不构成完整沙箱；请只与可信机器配对，不要把端口直接暴露到公网。

## 3.1 验证状态（2026-12-28）

| 平台 | 验证方式 | 状态 |
|---|---|---|
| macOS arm64 | 本机 `cargo build` / `cargo test` / `cargo clippy -D warnings` / GUI 冒烟 | ✅ 全绿；托盘、桌宠置顶、桌宠窗口均实机跑过 |
| macOS x86_64 | CI `cargo check` | ✅ |
| Linux x64 / arm64 / armv7 / x86 | CI `cargo check` | ✅（未在真机跑 GUI） |
| Windows x64 / arm64 / x86 | CI `cargo check` | ✅（未在真机跑 GUI；托盘与置顶未实测） |

> 本机尝试过交叉 `cargo check --target x86_64-pc-windows-msvc`：`ring`（rustls 依赖）的 build script
> 需要 MSVC 工具链编译 C 代码，本机没有，因此**本地无法完成 Windows 侧编译校验**；
> Windows 分支依赖 GitHub Actions 的 `cargo check` 矩阵兜底。新增平台相关代码时请保持
> `cfg` 分支尽量小，并把可测逻辑抽成纯函数（参考 `platform::title_matches`）。

## 4. 新增功能的检查项

- 是否引入了 C 依赖？（禁止：armv7/arm64 交叉编译会失败）
- 是否调用了平台外部命令？（必须走 `open_in_file_manager` / `open_external` 这类集中封装）
- 是否有降级路径？（无法实现时必须给出可用替代，并在本表登记）
- 是否更新了 `.github/workflows/ci.yml` 的 `cargo check` 矩阵？
