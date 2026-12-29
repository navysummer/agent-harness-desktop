# 架构规范（Enterprise Architecture）

本文档是本仓库的架构宪法：任何改动不得违反此处的分层规则；需要偏离时，先改本文档并说明理由（以 ADR 记录）。

## 1. 总体风格：端口与适配器（六边形架构）+

UI 是最外层的可替换视图；内核（Pi / Claude Code / Codex…）是被驾驶的外部进程。领域逻辑不依赖任何 UI、文件系统、进程或网络的具体实现。

## 2. Crate 分层与依赖方向

```mermaid
flowchart TD
    APP["ah-app（UI 层：Slint 视图 + 视图模型）"] --> SVC["ah-services（应用层：用例编排）"]
    SVC --> PORTS["ah-ports（端口层：trait 定义）"]
    KPI["ah-kernel-pi（适配器：Pi 内核）"] --> PORTS
    INFRA["ah-infra（基础设施：文件/keyring/进程/日志）"] --> PORTS
    REMOTE["ah-remote-server（远程主机服务：std HTTP/1.1）"] --> PORTS
    PORTS --> DOM["ah-domain（领域层：纯类型与规则）"]
    KPI --> DOM
    INFRA --> DOM
    SVC --> DOM
    APP --> DOM
```

硬性规则（CR 时强制）：

1. **依赖只能自上而下指向端口/领域，绝不允许反向或跨层**：`ah-app` 不得直接 use `ah-infra` 的具体实现（组装只在 app 的 composition root `main.rs` 完成）；`ah-domain` 不依赖任何其他内部 crate。
2. **领域层零 IO**：`ah-domain` 只允许 `serde`（数据序列化）与标准库；不得出现 tokio / 文件 / 网络。
3. **端口层只有 trait 与纯类型**：`ah-ports` 不含实现。
4. **异步运行时只存在于 infra 与 adapters**：`ah-services` 面向 future 编排（M1 起），但不直接 spawn 运行时；运行时由 app 的 composition root 启动。
5. **UI 不懂内核**：Slint 文件与视图模型只消费 `ah-services` 暴露的快照/事件模型，绝不直接触碰适配器或配置文件。

| Crate | 职责 | 允许依赖 |
|---|---|---|
| `ah-domain` | 内核事件模型、供应商 Profile、会话/运行领域类型与纯函数规则 | serde, std |
| `ah-ports` | `KernelAdapter`、`ConfigStore`、`SecretStore` 等端口 trait | ah-domain |
| `ah-kernel-pi`（及后续每内核一个 crate） | 内核协议适配：spawn、JSONL 解析、原生配置写入器 | ah-ports, ah-domain, tokio |
| `ah-infra` | 端口的通用实现：文件配置仓、钥匙串、进程执行、tracing 初始化 | ah-ports, ah-domain, tokio, keyring, reqwest… |
| `ah-remote-server` | 远程主机服务：`std::net` 手写 HTTP/1.1，只依赖 `RemoteKernelHost` 端口（ADR-0013） | ah-ports, ah-domain, serde_json |
| `ah-services` | 用例编排：内核注册/切换、供应商切换流程、会话服务 | ah-ports, ah-domain |
| `ah-app` | Slint UI、视图模型、composition root | ah-services, ah-domain, slint |

## 3. 工程约定

- **错误**：每 crate 用 `thiserror` 定义自己的错误枚举；跨层只传本层错误，应用层负责映射成 UI 可展示的消息。禁止 `unwrap()` 出现在非测试代码（clippy `unwrap_used` 在 CI 门禁逐步收紧）。
- **日志**：统一 `tracing`，infra 提供唯一初始化入口；关键路径（进程生命周期、配置写入、密钥存取）必须有 span。日志中严禁出现 API Key 明文。
- **测试**：领域层与服务的纯规则必须带单元测试；适配器协议解析用录制的 fixture 做金测（golden tests）；infra 的原子写、备份逻辑带集成测试。
- **命名**：crate 前缀 `ah-`（agent-harness）；模块名单数名词；trait 以能力命名（`ConfigStore` 而非 `ConfigStoreImpl`）。
- **CI**：fmt + clippy（`-D warnings`）+ test + 全目标矩阵 `cargo check`（见 `.github/workflows/ci.yml`）。
- **配置写入安全**（cc-switch 模式的核心风险）：一切对内核原生配置的写入必须"临时文件 + fsync + rename"原子替换，替换前保留 `.bak`，且只改关键字段（地址/密钥/模型），其余内容原样保留。

## 4. 架构决策记录（ADR）

### ADR-0001 UI 采用 Slint，不采用 Tauri/Electron
需求要求覆盖 x86 → arm32 全矩阵且单二进制原生体验；Electron/WebView 体积与架构覆盖不满足；Tauri 与 Slint 职责重叠。选择 Slint + winit/FemtoVG 后端。

### ADR-0002 内核以"端口 + 适配器"建模，内核是外部 CLI 进程
本项目不重写 agent loop（与"内核拥有执行"的定位一致）；每个内核一个适配器 crate，统一事件模型只覆盖各家交集，差集能力在对应内核启用时才暴露。

### ADR-0003 供应商切换 = 原子写入内核原生配置文件
参考 cc-switch：配置以"每内核一份供应商列表 + 一键启用"组织；密钥进系统钥匙串，JSON 只存 keyring 引用；写入只动关键字段并保留备份。

### ADR-0004 Git 通过 git CLI 子进程集成，不引入 git2
libgit2 的 C 依赖会显著恶化 arm32 交叉编译；git CLI 在所有目标平台可用。

### ADR-0005 运行历史以 JSONL 文件存储，暂不引入 SQLite
追加写零依赖、可 diff、可直接作 Trace 回放源；待 P2 出现查询/对比需求再评估。

### ADR-0006 配置统一为 TOML，目录 `.agent-harness-desktop`
界面偏好、提示词、供应商列表、检查点索引统一落在 `~/.agent-harness-desktop/`（Windows 为 `%USERPROFILE%\`）的 TOML 文件中；运行日志保持 JSONL（追加写、可 diff、Trace 回放源）。首次启动从旧 `~/.agent-harness` 复制迁移，旧 JSON 仍可回退读取。理由：TOML 可读可 diff、与内核自身配置（codex/grok/kimi 均为 TOML）一致；避免"一个应用三种格式"。

### ADR-0007 主题以令牌为核心，界面文案禁止硬编码
所有颜色/圆角/字号来自 `crates/app/ui/theme.slint` 的 `Theme` 全局；新增主题 = 新增令牌表项，不是新增组件。界面层禁止硬编码颜色与中文文案（文案走 `UiTexts`）。规范见 [ui-spec.md](ui-spec.md) §2。

### ADR-0008 运行记录来自内核会话日志（与 pi-harness 同构）
运行历史不只看应用自己的 journal：`PiKernelAdapter::session_runs` 按 pi-harness 的 `runs-from-session` 规则从 `~/.pi/agent/sessions/*/*.jsonl` 重建运行（每个 user 消息一个 run、usage/cost 累加、toolCall→span、toolResult→耗时与成败、写入类工具→产物），并用 mtime 缓存避免重复解析。这样在本应用之外启动的 pi 会话也能在控制台看到。

### ADR-0009 内核探测必须带超时且不在 UI 线程执行
`--version` 探测可能挂起（等 stdin / 网络 / 钥匙串），因此：`ah_infra::probe_version` 统一 1.5s 超时并杀进程；`AppState` 缓存探测结果，只在工作线程刷新。违反此约束会导致窗口创建前卡死。

### ADR-0010 主题包与桌宠包是"纯数据 + 严格校验"，内置资源为保留 id
主题包（`theme.toml`）与桌宠包（`pet.toml` + 精灵表 PNG）都只允许数据，导入路径不执行任何内容：
id 仅允许 ascii 字母/数字/`-`/`_` 且禁止 `.`/`..`（防路径逃逸），颜色必须为 hex，精灵表只校验 PNG IHDR
与行列数而不解码像素（`ah-domain` 保持零 IO）。内置包（藕紫 / 墨金）首次启动物化到配置目录便于用户复制，
但 id 保留：不可删除、不可被导入覆盖；删除当前使用中的包时服务层自动回退/清空选择，界面永远有可用令牌。
理由：主题/桌宠来自用户可编辑的文件夹，是唯一"外部内容进入界面"的通道，必须用数据契约把可执行面收敛为零。

### ADR-0011 图标与托盘：资产入库、按平台接线，Linux 不提供托盘
应用图标与托盘图标都由 `scripts/gen_icons.py`（纯标准库）生成并入库：`assets/icons/`
含 `icon.svg`（设计源）、`app-{16..512}.png`、`app.ico`、`app.icns`、`tray-{16,22,32}.png`、
`tray-template-{16,22,32}.png`（macOS 模板图）与 `tray-22.rgba`（托盘代码直接嵌入，免图像解码）。
发布链路按平台接线：macOS 用 `AppIcon.icns` + `CFBundleIconFile`，Windows 用 `app.ico`（安装器与快捷方式），
Linux 用 `.desktop` + hicolor PNG。理由：Slint 未暴露窗口图标与事件循环 API，OS 级图标必须由打包层提供；
托盘宿主用 `tray-icon`（版本钉在 0.26：更新的版本要求 rustc 1.92）按平台条件编译：
macOS 在主线程、`app.run()` 之前创建状态栏项并使用模板图；Windows 依赖主线程消息循环
（Slint 的 winit 循环提供），菜单为"显示主窗口 / 退出"，左键唤回窗口。Linux 需要 GTK +
libappindicator（会引入 C 依赖，破坏 armv7/arm64 交叉编译），因此保持无托盘（窗口仍可从任务栏恢复），
与"跨架构不背 C 依赖"的总原则一致。

### ADR-0012 多内核并行编排 = 一线程一任务 + 可选 worktree 隔离（P2-13）

需求评估时 P2-13 暂缓的理由是"pi RPC 没有多会话编排接口、worktree 隔离要引 git2 或额外编排层"。
本次采用最小可行方案：**编排是应用层能力，不依赖内核协议**。

- 一个 **计划**（`OrchestrationPlan`）由若干任务组成，每个任务自带内核与提示词，
  所以一个计划天然可跨多个内核（`KernelService::start_session_for` 不再限制"当前内核"）；
- 每个任务一个工作线程，共用同一套 `KernelSession` 事件流；取消标志在轮询边界检查，
  超时与错误只影响该任务；
- 隔离用 `git worktree add -b ah/<plan>/<task>`（git CLI，ADR-0004），
  worktree 落在配置目录的 `worktrees/` 下，不污染项目工作区；
  同名分支已存在时复用（`rev-parse --verify` 判定），重跑不会因旧分支失败；
- 计划持久化为 `orchestrations.toml`（ADR-0006）；运行结果不进磁盘，由服务层快照供 UI 轮询；
- 任务可声明上游任务（`depends_on`）：未知 id / 自依赖 / 环在 `validate_plan` 就被拒绝
  （Kahn 拓扑校验），下游等上游全部成功后才启动（条件变量唤醒），并把上游输出注入提示词；
  上游失败则下游直接标记失败、不执行。任务间并行度不受影响；
- 角色（Agent Teams 第一刀）：任务可带 `role`（内置 `planner` / `coder` / `reviewer` / `tester`），
  角色只决定提示词前缀（`with_role_prompt`），未知角色在 `validate_plan` 就被拒绝；
  `team_plan` 一键生成「规划 → 实现 →（审查 ∥ 测试）」的 DAG 计划。角色不是内核能力，
  所以这里只做"提示词层面的分工 + 依赖编排"，不做角色间通信或自动仲裁；
- 单任务重跑：`rerun_task` 重置该任务状态并新起一个 worker，其余任务保留结果；
  运行状态用活跃 worker 计数（而不是布尔 `finished`），重跑前清掉取消/超预算标志；
  上游必须已成功（下游重跑要用它们的输出），否则直接报错；
- 计划级花费上限（P2-12 预算在编排上的落地）：`OrchestrationPlan.max_cost_usd`，任务花费取自内核
  `UsageReported`；每个任务结束后累计检查，超限则置 `over_budget` 标志，剩余任务直接中止
  （不再启动），正在运行的任务在下一次轮询边界 `abort`。上限为 0 表示不限制；
- review → fix 循环：审查角色以 `VERDICT: PASS|FAIL` 结尾（`verdict()` 取最后一行），
  计划用 `fix_rounds` 限轮数；`fix_round` 在有 FAIL 时派生 `<id>-fix<n>` 计划（实现者提示词追加
  审查意见，DAG 不变）并运行，返回 `Started / NotNeeded / Exhausted`——不做自动收敛判断，
  由人或轮数上限决定何时停；
- 合并回主干：`git merge --no-ff -m "orchestrate(<plan>): merge task <id>"`（ADR-0004 的 git CLI），
  冲突时用 `diff --diff-filter=U` 列出文件并 `merge --abort` 还原仓库，结果分类为
  `Merged / UpToDate / Conflict`（纯函数 `classify_merge`）。不做自动解决冲突，
  也不做跨任务合并顺序优化（按计划顺序依次合并，遇冲突即停）。

理由：编排的本质是"把多个会话并行拉起来并收集结果"，这层逻辑本来就在应用层；
把它做在应用层而不是等内核提供编排协议，既不阻塞也不假装。
真正的 DAG / 任务依赖 / 自动合并仍留给内核能力到位后再做。

### ADR-0013 远程主机：极小 HTTP/1.1 JSON 协议，服务端随主程序发布

参考实现的"设置 → 远程"需要远程协议与服务端，仓库内两者都没有。
本 ADR 定义并实现了两者，原则是**不引入新依赖**：

- **协议**（`ah_domain::remote` 模块注释）：`POST /v1/pair`（无鉴权，但请求体必须带配对令牌）、
  `GET /v1/health`、`GET /v1/sessions?kernel=&cwd=`、`POST /v1/prompt`（Bearer 令牌）；
  提示词请求体带 `"stream": true` 时响应为 `application/x-ndjson`（逐行 `{"delta":…}`，
  末行 `{"done":true,…}` 或 `{"error":…}`），不带则仍是一次性 JSON；
  文件路由 `GET /v1/files?path=`、`GET /v1/file?path=`、`POST /v1/file`（全部要求 Bearer 令牌，
  文本文件、大小上限 2 MiB、写入原子）、`GET /v1/blob?path=`、`POST /v1/blob`（base64 二进制，
  上限 8 MiB）；所有文件路径先 `canonicalize` 再按前缀判定是否落在白名单根目录内（越界 403，
  白名单为空 = 不限制）；
- **服务端**（新 crate `ah-remote-server`）：`std::net::TcpListener` + 手写 HTTP/1.1，
  连接一线程，零 C 依赖、零异步运行时；通过 `ah_ports::RemoteKernelHost` 端口调用内核，
  因此不反向依赖 `ah-services`；宿主实现 `ah_services::KernelHostBridge` 在应用层。
  随主程序发布：`agent-harness --remote-serve`（无窗口）或在 设置 → 远程 里一键启动；
- **客户端**（`ah_infra::HttpRemoteClient`）：`reqwest::blocking` + rustls，与供应商探测同一技术栈；
- **密钥**：配对令牌进 keyring（`ah/remote/<id>`），`remote.toml` 只存引用；
  配对失败不会留下主机记录（先确认远端再落盘）。

理由：远程主机是"多机协作"的最小闭环（配对 + 健康 + 会话 + 提示词），
把协议定得很小才能用标准库实现，从而不破坏 armv7/arm64 交叉编译；
TLS 交给部署层（反向代理 / VPN），应用层不背 TLS 服务端依赖（见 platform-support §3）。
**文件访问的安全边界**：远程文件路由用与服务端相同的配对令牌鉴权，令牌持有者可以读写运行
该服务的账号能访问的文件——因此只应与可信机器配对，不要把端口直接暴露到公网。
目录白名单（`roots`）是第二道闸：`settings.toml` 的 `remote_roots` / `AH_REMOTE_ROOTS` 配置后，
每个请求路径都会先规范化再按路径前缀校验（`/a/bc` 不算 `/a/b` 的子路径），越界返回 403；
留空则仍是不限制（启动日志会提示）。白名单同时约束 `/v1/prompt` 与 `/v1/sessions` 的 `cwd`
（越界 403；配置了白名单时 `/v1/sessions` 必须显式给出 `cwd`），但**不限制内核进程自身的文件权限**——
需要更强隔离时由部署层用受限账号或只读挂载。

### ADR-0014 语音输入：capta 采集（零 C 依赖）+ 实时语音协议（tokio-tungstenite）

参考实现（pi-harness）的语音是**通话**：渲染进程用浏览器麦克风采集，主进程与所选 AI 语音服务
建立 WebSocket，把音频帧发给模型，由模型做识别/合成。本应用没有渲染进程的 `getUserMedia`，
因此按平台拆开实现，并且**不引入 C 构建依赖**：

- **采集**用 `capta`（纯 Rust）：Linux 走 PulseAudio 原生协议（Unix socket，兼容 PipeWire 的
  `pipewire-pulse`）、Windows 走 WASAPI、macOS 走 Core Audio，直接调用系统库，不链接 libasound；
  `capta::open` 给出单声道 f32 采样与采样率，`drop` 即停。
- **实时协议**用 `tokio-tungstenite`（rustls，纯 Rust）：按 `ah_domain::voice` 的适配器/协议
  生成 `session.update`（OpenAI Realtime `realtime-ga` / `realtime-compat-v1`）或 Gemini Live 的
  `setup`，音频以 base64 PCM16 帧发送（24 kHz，Gemini 16 kHz），从
  `conversation.item.input_audio_transcription.*` / `serverContent.inputTranscription` 收文本。
- **不做本地转换**：没有本地录音工具链（ffmpeg/arecord）与本地转写；采样在内存里转 PCM16 后
  直接送给模型，识别由 AI 模型完成。
- 设置页的适配器/协议/默认值/校验与 pi-harness 同源（见 ADR-0013 的配置部分）。
- 四个适配器均已接通：`openai-realtime`（`realtime-ga` / `realtime-compat-v1`，后者带
  `OpenAI-Beta: realtime=v1` 头）、`codex-live`（与 OpenAI 同路径）、`doubao-realtime`
  （OpenAI 兼容变体：`whisper-1` 转写、16 kHz 输入、`session.close` 结束、URL 不带 model）、
  `gemini-live`（`setup` + `key=` 查询参数）；默认值取 pi-harness
  （`gemini-3.8-live` / `Kore`，豆包 `1.3.0.0` / `zh_female_vv_jupiter_bigtts`）。
- 凭据：设置 → 实时语音 的「服务账号」填提供商 id 时，语音会话用该提供商的 endpoint（覆盖
  「API 基础地址」）与钥匙串密钥；留空回退到独立密钥 `ah/voice/api-key`（对齐 pi-harness 的
  providerKey 解析）。未知账号 id 明确报错。
- 错误：服务端 `error` 事件按 pi-harness 的错误码映射成可操作的中文提示
  （`DOUBAO_KEY_REJECTED` / `DOUBAO_SERVICE_NOT_GRANTED` / `45000003`），未知码保留原文；
  录音中按 Esc 丢弃本次录音（不转写）。
- 已知限制：macOS 需要麦克风权限（`.app` 的 Info.plist 声明 `NSMicrophoneUsageDescription`）；
  Linux 需要 PulseAudio 或 pipewire-pulse。

### ADR-0016 通用 CLI 内核的配置管理：只接格式已知的 MCP / 子智能体

审计（2026-12-28）发现 `KernelAdapter` 的 30 个方法里 Pi 全部实现，13 个通用 CLI 适配器（现为 14 个，含 StepCode）只覆盖共享核心
（检测、会话、供应商环境变量、会话列表），MCP、子智能体、模型编辑、原生设置都落到 trait 默认值。
按"不假装写入"的原则补上**格式已知**的部分（`ah_kernel_generic::config`）：

- MCP：Claude Code（`~/.claude.json` 的 `mcpServers`，项目级 `.mcp.json`）、
  Codex（`~/.codex/config.toml` 的 `mcp_servers`）、Gemini CLI（`~/.gemini/settings.json` 的 `mcpServers`）；
  写入保留其他键、原子写 + `.bak`，TOML 侧省略 `null` 字段（TOML 不支持 null）。
- 子智能体：Claude Code 的 `~/.claude/agents/*.md`（frontmatter + 正文，与 Pi 同格式）。
- MCP 配置的格式清单（按各家真实配置补齐）：Claude Code（`~/.claude.json` `mcpServers`，项目 `.mcp.json`）、
  Codex（`~/.codex/config.toml` `mcp_servers`）、Gemini CLI（`~/.gemini/settings.json` `mcpServers`）、
  Kimi Code（`~/.kimi-code/mcp.json` `mcpServers`，项目 `.kimi-code/mcp.json`）、
  OpenCode（`~/.config/opencode/opencode.json` `mcp`，JSONC 解析，写回为纯 JSON）、
  MiniMax Code（项目级 `.mcp.json` `mcpServers`，由 CLI 的 `--project`/`approve`/`list` 确认；用户级 `~/.minimax-code/mcp.json` 为 best effort）、
  **Hermes**（`~/.hermes/config.yaml` `mcp_servers`，stdio 条目 `{command, args, env}` / HTTP 条目 `{url, headers}`，YAML 解析与写回）、
  **Grok Build**（`~/.grok/config.toml` `[mcp_servers.<name>]`，TOML；stdio `{command, args, env}` / streamable-http `{url, headers}`，自 xai-org/grok-build 源码 `McpServerTransportConfig` 确认）、
  **Antigravity**（`~/.gemini/config/mcp_config.json` 的 `mcpServers`，HTTP 条目键为 `serverUrl` 而非 `url`，由隔离 HOME 实跑 `agy mcp add` 验证）、
  **Oh My Pi**（agent 目录 `~/.omp/agent/mcp.json` 的 `mcpServers`，与 Claude Code 同形；omp 源码 `getAgentDir()` + 项目级 `.mcp.json`/`mcp.json` 回退发现）、
  **OpenClaw**（`~/.openclaw/openclaw.json`，JSON5/JSONC 宽容解析（注释、裸键、尾逗号），键为嵌套的 `mcp.servers`，写回为纯 JSON）、
  **DeepSeek Harness**（`dsh`：活动 profile 的 `~/.dsh/profiles/<profile>/cordis.patch.yml`，顶层是 loader 行列表；MCP 服务是 `@deepseek-ai/dsh-mcp-manager/server` 行，`config: {serverName, transport: stdio|streamable-http, command/args 或 url}`，自 `@deepseek-ai/dsh-mcp-manager` 文档确认；profile 取最近修改的目录，文件含 `!!js` 表达式时拒绝重写）、
  **ZCode**（`~/.zcode/cli/config.json` 的 `mcp.servers`，条目带显式 `type`：`{type: "stdio", command, args}` / `{type: "http"|"sse", url, headers}`；项目级 `<workspace>/.zcode/config.json` 同键，自 ZCode 源码 `adapters/src/config/schema.ts` 的 zod schema 确认，并用该 schema 验证过写回形状）；
  逐个排查结论（2026-12-29 初查，12-30 源码复查后接入）：Grok Build / Antigravity / Oh My Pi / OpenClaw / DeepSeek Harness / ZCode 均已在源码或实跑中验证格式并接入（ZCode 源码位于 `/Users/navysummer/Desktop/other/ZCode`）；至此 Pi 之外的全部 14 个通用 CLI 内核的 MCP 配置均已接通（加上 Pi 即 15 个可切换内核全覆盖）。按 ADR-0016，格式未校验就不接。
  外部 MCP 扫描同步覆盖：Kimi Code / OpenCode / Hermes / StepCode / Grok Build / Antigravity / Oh My Pi / OpenClaw / DeepSeek Harness（profile patch 行）/ ZCode。
- 原生供应商写入：Claude Code（`settings.json` 的 `env.ANTHROPIC_*`）、Codex
  （`config.toml` 的 `model_provider` + `[model_providers.<id>]`）与 Gemini CLI
  （`~/.gemini/.env` 的 `GEMINI_API_KEY` / `GOOGLE_GEMINI_BASE_URL` / `GEMINI_MODEL`，dotenv
  格式——该 CLI 通过 dotenv 加载凭据而非 JSON/TOML）——`activate_provider` /
  `read_providers` / `activate_native_provider` 都走 `provider_path(flavor, home)`，把供应商文件
  从 `primary_config()` 解耦；其余内核继续用环境变量注入；
- 原生设置（`native_settings` / `write_native_setting`）、模型目录与编辑（读/写内核自己的 `model`）、
  MCP 扫描（Claude Desktop / Cursor / Windsurf / VS Code + 各家 CLI）与会话历史
  （Claude Code / Codex 的 JSONL）对所有内核开放；
- `capabilities_for` 同步（`supports_mcp` / `supports_agents` / `supports_model_catalog` /
  `supports_native_config`），其余能力仍为 Pi 专属：
  模型目录与模型编辑需要内核自己的注册表，原生设置写入需要各家的 `settings.json` 键位。
  `supports_native_config` 现为 Pi / Claude Code / Codex / Gemini CLI。
- 未接的内核继续走 trait 默认值，界面按能力表隐藏对应分区，不会静默写错文件。

### ADR-0017 编排运行历史：JSONL 日志，与内核运行日志同构

`orchestration_runs.jsonl` 每行一条 `PlanRunRecord`（计划 id/名、结束时间、状态、任务快照）。
最后一个 worker 退出时追加（journal 失败只记 warn，不影响运行）；`history(limit)` 读最近 N 条并倒序。
界面用下拉在「当前运行」与历史之间切换，选历史时不覆盖内存里的最新运行状态。
选 JSONL 而非 TOML：追加写、可 diff、坏行可跳过（与 ADR-0005 的运行日志一致）。
