# agent-harness-desktop

跨平台跨架构的智能体驾驶舱桌面应用（Windows / Linux / macOS × x86 / x86_64 / arm32 / arm64，共 12 组合，其中 9 个可构建），Rust + Slint 原生实现。

- **配置目录**：`~/.agent-harness-desktop/`（TOML：`settings.toml` / `prompts.toml` / `providers/<kernel>.toml` / `checkpoints/index.toml`；运行日志 `runs.jsonl`）
- **界面与主题规范**：[docs/ui-spec.md](docs/ui-spec.md)（主题令牌、桌宠包格式、与 pi-harness 的交互一致性、平台矩阵）

- **UI 与功能形态**：驾驶舱式布局——工作区、会话、文件、Git、运行历史、控制台
- **供应商配置管理**参考 [cc-switch](https://github.com/farion1231/cc-switch)（预设模板、一键切换、写入内核原生配置文件）
- **差异化**：内核可插拔——默认 Pi（完整 RPC 流式），另支持 14 个可切换内核：Claude Code、Codex、Gemini CLI、Grok Build、OpenCode、OpenClaw、Hermes、MiniMax Code、Kimi Code、DeepSeek Harness、Antigravity、Oh My Pi、ZCode、StepCode（通用 CLI 适配器：PATH 检测安装与版本、无头模式逐行流式输出、运行历史/控制台/预算全功能；原生设置、模型目录/编辑、MCP 配置与扫描、会话历史等按各家真实格式逐个接入，见「状态」）

## 文档

- [UI / 主题 / 桌宠开发规范](docs/ui-spec.md)
- [跨平台 / 跨架构支持矩阵](docs/platform-support.md)
- [需求梳理与开发计划](docs/requirements-and-plan.md)
- [架构规范与 ADR](docs/architecture.md)

## 开发

```sh
cargo build          # 构建
cargo test           # 全部测试
cargo run -p harness-app  # 启动桌面应用
```

## 分层结构

```
crates/
  domain/       领域层：内核事件模型、供应商 Profile（零 IO）
  ports/        端口层：KernelAdapter / ConfigStore / SecretStore trait
  adapters/pi/  Pi 内核适配器（后续每内核一个 crate）
  infra/        基础设施：文件配置仓、密钥存取、tracing
  remote-server/ 远程主机服务（纯 std HTTP/1.1，无 C 依赖；ADR-0013）
  services/     应用层：内核注册表、供应商切换用例、编排与远程用例
  app/          UI 层：Slint 视图 + composition root
```

依赖方向与硬性规则见 [architecture.md](docs/architecture.md)。

## 状态

- **编排运行历史持久化**：`PlanRunRecord`（计划 id/名、结束时间、状态、任务）写入 `orchestration_runs.jsonl`；`OrchestrationService::with_run_store` 在最后一个 worker 结束时追加，`history(limit)` 按新到旧读取；界面结果区新增历史下拉（「当前运行」+ 最近 20 次），选中后结果列表显示该次运行的任务、花费与分支。带 infra 单测（追加/倒序/条数上限/坏行跳过）与服务层单测（运行完成即入库）。
- **编排的 review → fix 循环（Agent Teams 续）**：审查角色（reviewer）的提示词要求以 `VERDICT: PASS` / `VERDICT: FAIL` 结尾，`verdict()` 解析最后一行；`OrchestrationPlan.fix_rounds` （0 = 关闭，界面「修复轮数」字段）限定轮数；`OrchestrationService::fix_round(plan_id)` 在最新一次运行的审查者给出 FAIL 时生成派生计划 `<id>-fix<n>`（实现者提示词追加审查意见，DAG 不变）并运行，返回 `Started / NotNeeded / Exhausted`；界面结果区新增「修复一轮」。带领域单测（verdict 解析、派生计划）与服务层端到端测试（FAIL → 修复轮 → PASS → NotNeeded；轮数上限）。
- **语音输入的错误映射与取消**：适配器错误码按 pi-harness 的表映射成可操作的中文提示（`DOUBAO_KEY_REJECTED` → 检查火山引擎独立 API Key；`DOUBAO_SERVICE_NOT_GRANTED` → 开通 Seed-Realtime；`45000003` → 麦克风流中断），未知错误码保留服务端原文；录音中按 **Esc** 直接丢弃本次录音（不转写），并把麦克风按钮复位。带单测。
- **语音输入的凭据解析（对齐 pi-harness 的「服务账号」）**：`ProviderService::credentials(provider_key)` 返回该提供商的 endpoint 与钥匙串里的 API 密钥；设置 → 实时语音 的「服务账号」填提供商 id 时，语音会话用它的 endpoint（覆盖「API 基础地址」）与密钥，留空才回退到独立密钥 `ah/voice/api-key`；未知的账号 id 明确报错而不是静默降级。带服务层单测。
- **语音输入（采集 + 实时识别）**：`capta`（纯 Rust 麦克风采集：Linux 走 PulseAudio 协议、Windows 走 WASAPI、macOS 走 Core Audio，零 C 依赖）+ `tokio-tungstenite` 实时协议客户端。按 `ah_domain::voice` 的适配器生成 `session.update`（OpenAI Realtime `realtime-ga` / `realtime-compat-v1`）或 Gemini Live `setup`，音频以 base64 PCM16 帧发送（24k / Gemini 16k），从转录事件收文本；composer 新增麦克风按钮（录音中高亮，再点结束），识别结果插入输入框。真机验证：macOS 实测采集到 16 kHz 音频（35 帧 / 11200 采样点）；回环测试用本地 WebSocket 服务端验证 `session.update` → 2 帧音频 → `commit` → 收到转录文本。`doubao-realtime` 走 OpenAI 兼容变体（`whisper-1` 转写、16 kHz 输入、`session.close` 结束，URL 不带 model 参数），`codex-live` 与 `openai-realtime` 同一路径（Bearer + `?model=`）；`realtime-compat-v1` 额外带 `OpenAI-Beta: realtime=v1` 头；Gemini Live 默认值改为 pi-harness 的 `gemini-3.8-live` / `Kore`，豆包 `1.3.0.0` / `zh_female_vv_jupiter_bigtts`。回环测试覆盖 openai 与 doubao 两条链路。
- **OpenCode 会话历史（经 `sqlite3` CLI，不引入 C 依赖）**：读 `~/.local/share/opencode/opencode.db` （`session_v2` / `session_message` / `session_part`），按 `directory` 过滤会话，从 text / tool 部件重建转录（reasoning 不进视图），`sqlite3` 缺失或查询失败时返回空而不报错。会话标识为 `<db 路径>#<session id>`。带单测（临时库建表 + 真 sqlite3 查询）。
- **Kimi Code 会话历史（尽力而为）**：`~/.kimi-code/sessions/<session>/wire.jsonl` + `state.json`，按 `state.json` 的 cwd 过滤，从 `user_message` 与 `item_completed`（AssistantMessage）重建转录与运行。格式是按 CLI 二进制里的解码字段还原的，未拿到真实样本，带单测标注为 best effort。
- **Gemini CLI 会话历史**：按 `~/.gemini/projects.json` 的项目 id 找到 `~/.gemini/tmp/<id>/chats/session-*.jsonl`，解析其 patch 式 JSONL（`id`/`$patch`/`$rewindTo`/`$set` 记录：内容补丁覆盖、`removeIds`、回溯截断），接入列表 / 转录 / 运行重建。带单测。
- **更多内核的 MCP 配置**：按各家真实配置文件补上 **Kimi Code**（`~/.kimi-code/mcp.json` 的 `mcpServers`，项目级 `.kimi-code/mcp.json`）、**OpenCode**（`~/.config/opencode/opencode.json` 的 `mcp` 映射，条目为 `{type: local, command: [...]}` / `{type: remote, url}`，支持 JSONC 注释解析）与 **MiniMax Code**（项目级 `.mcp.json` 的 `mcpServers`，由 CLI 的 `--project`/`approve`/`list` 子命令确认；用户级 `~/.minimax-code/mcp.json` 为 best effort）、**Hermes**（`~/.hermes/config.yaml` 的 `mcp_servers` 映射，stdio 条目 `{command, args, env}` / HTTP 条目 `{url, headers}`，YAML 解析与写回）、**Grok Build**（`~/.grok/config.toml` 的 `[mcp_servers.<name>]`，TOML，格式自 xai-org/grok-build 源码确认）、**Antigravity**（`~/.gemini/config/mcp_config.json` 的 `mcpServers`，HTTP 条目键为 `serverUrl`，由隔离 HOME 实跑 `agy mcp add` 验证）、**Oh My Pi**（agent 目录 `~/.omp/agent/mcp.json` 的 `mcpServers`，omp 源码 `getAgentDir()` 确认）、**OpenClaw**（`~/.openclaw/openclaw.json`，JSON5/JSONC 宽容解析——注释、裸键、尾逗号，嵌套键 `mcp.servers`，自 openclaw 源码确认；写回为纯 JSON）、**DeepSeek Harness**（活动 profile 的 `~/.dsh/profiles/<profile>/cordis.patch.yml` loader 行列表，MCP 服务是 `@deepseek-ai/dsh-mcp-manager/server` 行，`config: {serverName, transport: stdio|streamable-http, …}`，自 `@deepseek-ai/dsh-mcp-manager` 文档确认；含 `!!js` 表达式时拒绝重写）、**ZCode**（`~/.zcode/cli/config.json` 的 `mcp.servers`，条目带显式 `type`：`{type: stdio, command, args}` / `{type: http|sse, url, headers}`；项目级 `<workspace>/.zcode/config.json` 同键，自 ZCode 源码 `adapters/src/config/schema.ts` 的 zod schema 确认并用其验证过写回形状）。能力表 `supports_mcp` 同步扩展到 13 个内核（上述 + Claude Code / Codex / Gemini CLI）；至此 Pi 之外**全部 14 个通用 CLI 内核**的 MCP 配置均已接通。外部 MCP 扫描同步覆盖 Grok Build / Antigravity / Oh My Pi / OpenClaw / DeepSeek Harness（profile patch 行）/ ZCode。写回会丢掉 opencode.json 与 openclaw.json 里的注释（文档已注明）。
- **原生供应商写入（对齐 Pi 的 activate_provider）**：Claude Code 写 `~/.claude/settings.json` 的 `env.ANTHROPIC_BASE_URL` / `ANTHROPIC_AUTH_TOKEN` / `ANTHROPIC_MODEL`；Codex 写 `~/.codex/config.toml` 的 `model_provider` / `model` / `[model_providers.<id>]`（含 `base_url`、`env_key`）；Gemini CLI 写 `~/.gemini/.env`（dotenv）的 `GEMINI_API_KEY` / `GOOGLE_GEMINI_BASE_URL` / `GEMINI_MODEL`（该 CLI 通过 dotenv 加载凭据，非 JSON/TOML）；`read_providers` 把原生配置读成 `native:` 前缀的条目（Claude Code 的环境变量块、Codex 的 `model_providers`、Gemini 的 `.env`），`activate_native_provider` 切换原生供应商时改 `model_provider` / 模型。其他内核仍走环境变量注入，能力表 `supports_native_config` 只对 Pi / Claude Code / Codex / Gemini CLI 为真。带 3 组单测（含 dotenv 读写与引号往返）。
- **新增 StepCode 内核**：按本机 `~/.stepcode`（`bin/step`，0.3.1）接入——执行名 `step`、无头模式 `-p`、环境变量 `STEP_API_KEY` / `STEP_BASE_URL` / `STEP_MODEL`、配置 `~/.stepcode/config.toml` 与 `~/.stepcode/models.json`；MCP 用 `config.toml` 的 `mcp_servers`（TOML）；默认模型键为 `defaultModel`；会话日志与 Pi 同构（`~/.stepcode/sessions/--<encoded cwd>--/*.jsonl`，`session` 头 + `message` 条目），已接入列表 / 转录 / 运行重建。探测目录新增 `~/.stepcode/bin`。带单测。
- **所有内核的功能对齐（审计补齐）**：通用 CLI 适配器补齐了 Pi 之外缺失的能力——**原生设置**（`native_settings` / `write_native_setting`：按内核主配置文件读写 JSON/TOML，点路径建嵌套对象、保留其他键、原子写）；**模型目录与模型编辑**（读内核自己的 `model` 设置，`catalog_models` / `config_models` / `save_model` / `delete_model` 走同一文件）；**MCP 扫描**（`scan_external_mcp`：Claude Desktop / Cursor / Windsurf / VS Code + Pi / Claude Code / Codex / Gemini CLI / MiniMax Code / Kimi Code / OpenCode / Hermes / StepCode / Grok Build / Antigravity / Oh My Pi / OpenClaw / DeepSeek Harness，按名去重）；**会话历史**（Claude Code 的 `~/.claude/projects/<slug>/*.jsonl` 与 Codex 的 `~/.codex/sessions/**/*.jsonl`：列表、转录、运行重建）。能力表同步：模型目录对全部内核开放。其余仍按能力表降级。
- **通用 CLI 内核的 MCP 与子智能体（审计补齐）**：`ah_kernel_generic::config` 为格式已知的内核接上配置管理——Claude Code（`~/.claude.json` 的 `mcpServers` + `~/.claude/agents/*.md` + 项目级 `.mcp.json`）、Codex（`~/.codex/config.toml` 的 `mcp_servers`）、Gemini CLI（`~/.gemini/settings.json` 的 `mcpServers`）；写入保留文件里的其他键、原子写 + `.bak`。`capabilities_for` 同步：这三个内核 `supports_mcp` 为真，Claude Code 另加 `supports_agents`。其余内核仍明确报「暂不支持」而不是假装写入。带 4 组单测。
- **实时语音配置对齐 pi-harness**：新增 `ah_domain::voice`——四个适配器（`openai-realtime` / `gemini-live` / `codex-live` / `doubao-realtime`）、两个协议（`realtime-ga` / `realtime-compat-v1`），默认值照抄 pi-harness（endpoint `https://api.openai.com/v1`、model `gpt-realtime`、voice `marin`、profile `realtime-ga`；豆包 `https://openspeech.bytedance.com/api/v3`；Gemini Live 的 BidiGenerateContent 地址）。设置 → 实时语音 的「语音服务」「协议」改为下拉（按 pi-harness 的取值），切换适配器时按需补齐空字段、并清掉不适用协议；保存前按 pi-harness 的规则校验（未知适配器/协议、协议只适用于 OpenAI Realtime 且必填、启用时必须有 endpoint）。带领域层单测（适配器/协议/默认值/校验）。音频管线（麦克风采集 + WebSocket 实时协议）仍未接，见 ADR-0014。
- **编排单任务重跑**：`OrchestrationService::rerun_task(plan_id, task_id)` 只重跑最新一次运行里的一个任务（其余任务保留原结果，结果列表不丢），依赖该任务的下游不受影响；上游任务必须已成功（否则报错，避免用不完整输入重跑）；未运行过的计划或未知计划/任务直接报错。运行模型从 `finished: bool` 改为**活跃 worker 计数**，所以重跑会让该次运行重新变为「运行中」，重跑前会清掉取消/超预算标志。带服务层测试：flaky 内核首次失败、重跑成功；重跑只多起一个会话（计数验证 b 未被重跑）；上游失败时拒绝只重跑下游。
- **编排计划级花费上限**：`OrchestrationPlan.max_cost_usd`（0 = 不限制；界面「花费上限 USD」字段，载入计划时回填、新建时清空）。任务的花费取自内核 `UsageReported`（`TaskRun.cost_usd`），每个任务结束后检查计划累计花费，超限即把剩余任务标记为「已取消（计划超出花费上限）」且不再启动；快照暴露 `cost_usd` 合计，结果行显示 `$0.02 · …`，结果区标题行显示总花费。带服务层测试：每任务 $0.02、上限 $0.01 时后续任务被中止且未执行；上限为 0 时不限制。
- **编排角色与团队计划（Agent Teams 第一刀）**：任务可带 `role`（内置 `planner` / `coder` / `reviewer` / `tester`，未知角色在保存前就被拒绝），角色前缀自动拼进任务提示词（`with_role_prompt`）；「团队计划」按钮按目标一键生成四任务 DAG：规划 → 实现 →（审查 ∥ 测试），内核取当前内核、目录取项目目录。任务表单新增「角色」输入框，草稿行显示角色。服务层测试验证四人按依赖顺序执行、角色前缀与上游输出都真的到达了内核。
- **远端目录白名单同时约束内核会话**：配置白名单后 `/v1/prompt` 与 `/v1/sessions` 的 `cwd` 也必须落在白名单内（越界 403），且 `/v1/sessions` 必须显式给出 `cwd`（服务端不再用自身工作目录兜底）；留空仍是不限制。真机验证：白名单外启动会话 403、缺 `cwd` 400、白名单内 200。
- **远端目录白名单**：`ServerConfig::with_roots` 让文件路由只允许访问指定目录——服务端启动时把根目录规范化，每个请求路径先 `canonicalize` 再按路径前缀判定（`/a/bc` 不算 `/a/b` 的子路径），越界返回 403；留空仍是不限制（并在启动时打日志提醒）。配置入口：设置 → 远程 的「允许访问的目录」（`settings.toml` 的 `remote_roots`，每行一个或分号分隔）与 `--remote-serve` 的 `AH_REMOTE_ROOTS`；配置了不存在的根目录会在启动时直接失败而不是静默放开。带服务端单测（含 `..` 绕行）与回环集成测试。
- **远端二进制传输**：协议新增 `GET /v1/blob?path=`、`POST /v1/blob`（base64 over JSON，上限 8 MiB，同样受目录白名单约束）；`FileStore` 新增 `read_bytes`/`write_bytes`（写入原子），客户端/服务层对应用例；设置 → 远程 的远端文件区新增「上传… / 下载…」（本地文件选择与保存对话框，二进制安全）。回环集成测试覆盖二进制往返与文本路由拒绝二进制；真机验证 6 字节非 UTF-8 文件往返一致。
- **编排分支合并**：`GitRunner::merge_branch`（`git merge --no-ff`）把任务分支合回当前分支；冲突时列出未合并路径并 `merge --abort` 还原仓库（`MergeStatus::{Merged,UpToDate,Conflict}`，纯函数 `classify_merge` 带单测）；服务层 `merge_task` / `merge_plan`（遇冲突即停），界面结果区新增「合并分支 / 合并全部」。带真实 git 集成测试（worktree 建分支 → 提交 → 合并 → 再合并为 UpToDate → 冲突还原）。
- **远端文件**：协议新增 `GET /v1/files?path=`、`GET /v1/file?path=`、`POST /v1/file`（均需 Bearer 令牌）；服务端经 `RemoteKernelHost` 文件端口实现（宿主注入 `FileStore`，写入原子），客户端 `list_dir`/`read_file`/`write_file`；设置 → 远程 新增「远端文件」区：目录浏览（点目录进入 / 点文件打开）、路径直接打开、编辑后保存到远端。带真实客户端↔服务端回环测试与真机验证（列目录带大小、读文件、写文件、无令牌 401）。
- **编排 DAG（任务依赖）**：任务可声明上游任务（`depends_on`，界面「依赖」输入框填上游任务 id，草稿行会显示 id）。领域层用 Kahn 拓扑校验未知依赖 / 自依赖 / 环（带单测），`task_prompt_with_upstream` 把上游输出注入下游提示词；服务层下游任务在上游全部成功后才启动（条件变量唤醒，取消可感知），上游失败则下游直接标记失败且不执行。
- **远程流式输出**：`POST /v1/prompt` 支持 `"stream": true`，服务端返回 `application/x-ndjson`（`{"delta":…}` 增量 + 末尾 `{"done":true,"session_id","output"}` 或 `{"error":…}`）；客户端 `prompt_stream` 逐行读取并回调，`KernelService::run_prompt_streaming` 把内核 `TextDelta` 实时吐出（`run_prompt_once` 复用同一实现）。设置 → 远程 的「发送」改为流式，增量文本进状态缓冲、由 60ms UI 轮询按版本号同步到回复区。带真实客户端↔服务端流式回环测试；真机验证：`--remote-serve` 下 curl 流式请求收到多条 delta 后再收到 done。
- **多内核并行会话编排（requirements P2-13，已交付）**：新增「编排」页 + `ah_domain::orchestration` / `ah_ports::OrchestrationStore` / `ah_services::OrchestrationService` / `TomlOrchestrationStore`。一个计划 = 若干独立任务，每个任务自带内核与提示词（`KernelService::start_session_for` 可驱动任意内核，一个计划可跨内核），**一线程一任务**并行执行，可取消；勾选「隔离（worktree）」的任务在独立 `git worktree`（`ah/<plan>/<task>` 分支，位于配置目录 `worktrees/`）中运行，同名分支重跑时复用。计划持久化在 `orchestrations.toml`，结果由服务层快照供界面轮询。纯规则（校验 / 分支命名 / 状态汇总 / slug）带单测；服务层用 echo 内核 + 假 git 验证并行、隔离、失败隔离（ADR-0012）。
- **远程主机（设置 → 系统 → 远程，已交付）**：协议与服务端均在本仓落地——`ah_domain::remote` 定义极小 HTTP/1.1 JSON 协议（`/v1/pair` `/v1/health` `/v1/sessions` `/v1/prompt`，Bearer 鉴权），新 crate `ah-remote-server` 用 `std::net` 手写服务端（零 C 依赖、零异步运行时），随主程序以 `agent-harness --remote-serve` 发布（或在页面上一键启动本机服务）；客户端 `ah_infra::HttpRemoteClient`（reqwest + rustls）。页面支持配对、健康检查、主机列表、远端会话列表与远端提示词，令牌存 keyring（`ah/remote/<id>`），`remote.toml` 只存引用。带真实客户端↔服务端回环集成测试；真机验证：`--remote-serve` 下 `/v1/health` 返回本机 9 个已装内核、`/v1/sessions` 列出真实 pi 会话、`/v1/prompt` 经 pi RPC 返回 `pong`（ADR-0013）。
- **设置侧栏可滚动**：导航项总数已超过小窗口高度（系统分组会被裁掉），设置子导航改为 `Flickable`，底部版本页脚始终可见。
- **修复：HEAD 引用了缺失模块导致整个 workspace 无法编译**——`ah-domain::{theme,pet}`、`ah-ports::{theme,pet}`、`ah-infra::{theme_store,pet_store}`、`ah-services::{theme_service,pet_service}` 与 `ah-kernel-pi::runs` 均已补齐（本轮），`cargo fmt --check` / `cargo clippy --all-targets -D warnings` / `cargo test --workspace` 全绿。
- **主题包与桌宠包落地**（docs/ui-spec.md §2/§3）：主题包为纯数据 `theme.toml`（双模式 12 个颜色令牌 + 5 色强调色板 + 圆角 + 可选字体），校验 id 防路径逃逸、颜色必须是 hex、圆角 0..=48 且 base ≤ lg ≤ card；内置“藕紫”“墨金”首次启动写入 `<配置目录>/themes/<id>/`，为保留 id（不可删除/覆盖）。设置页主题包列表支持导入文件夹、使用、删除（删除当前项自动回退内置），导入即激活并立即重绘。桌宠包为 `pet.toml` + 精灵表 PNG（校验清单、IHDR 帧尺寸整数倍、行列数覆盖所有动画），支持导入文件夹、切换、删除，删除当前项自动清空选择；`preview.png` 可选。导航栏主题按钮改为真实切换（持久化 `dark_theme` 并重新投影令牌），此前只改内存状态。规范见 [docs/ui-spec.md](docs/ui-spec.md)。
- **控制台运行历史接入 pi 会话日志**（ADR-0008 落地）：`ah-kernel-pi::runs` 按 runs-from-session 规则从 `~/.pi/agent/sessions/*/*.jsonl` 重建运行——每个 user 消息一个 run、assistant usage/cost 累加、`toolCall` 内容块→工具 span、`toolResult`→耗时与成败、`write`/`edit` 工具→产物，`stopReason` 决定完成/失败/中断，并按文件 mtime 缓存避免重复解析。控制台与运行页因此能看到在本应用之外启动的 pi 会话（附 `--ignored` 真机测试）。
- **资源市场落地（本地目录，离线优先）**：`ah-domain::market` + `ah_ports::MarketStore` + `ah_infra::FsMarketStore` + `ah_services::MarketService`。市场是 `<配置目录>/market/{themes,pets}/<id>/` 本地目录，扫描复用主题/桌宠的同一套校验（清单、id 与文件夹一致、精灵表 IHDR 行列数），因此"列出来的包一定能装"。设置 → 资源市场支持 主题/桌宠/已安装 三个 Tab、搜索、刷新、一键安装（安装即启用）与卸载（"已安装"Tab 直接列出两个存储里的全部包，不依赖市场目录），并可"打开市场目录"。无网络依赖。
- **图标体系统一（主题驱动）**：新增 `NavIcon` 共享组件，24×24 线性图标、1.7px 描边，导航栏与设置子导航共用；移除设置子导航里的 emoji（🎤⚡📋🎨🐾🛒🧩），所有条目都有图标。图标颜色只取两个令牌 `Theme.icon` / `Theme.icon-active`，由主题包新增的可选键 `icon` / `icon_active` 决定（缺省回退 `text_dim` / 当前强调色，旧主题包无需改动）。导航栏图标改为在药丸内居中、药丸在 56px 轨道内左右各留 6px，修正"图标贴左"。
- **发布打包补齐（M5 收尾）**：`release.yml` 现在覆盖全矩阵——Windows 出 NSIS 安装包（x64 原生 + arm64 交叉）、Linux 出 **deb**（amd64 / arm64 / armhf）与 **rpm**（x86_64 / aarch64 / armv7hl）并额外出 **AppImage**（x86_64），macOS 仍是 `.app` zip + dmg；交叉构建的裸二进制仍保留。新增「Resolve build output」步骤统一解析`target/release` 与 `target/<triple>/release` 的产物路径，NSIS 脚本按目标替换 `File` 路径。（CI 侧改动，本机只做了 YAML 校验与 spec 生成校验。）
- **图标与托盘资产落地**：`scripts/gen_icons.py`（纯标准库，可复现）生成 `assets/icons/`——`icon.svg` 设计源、`app-{16..512}.png`、`app.ico`、`app.icns`、`tray-{16,22,32}.png`、macOS 模板图 `tray-template-*` 与可直接嵌入的 `tray-22.rgba`。发布链路按平台接线：macOS `.app` 带 `AppIcon.icns` + `CFBundleIconFile`，Windows NSIS 用 `app.ico`（安装器与快捷方式），Linux deb 安装 `.desktop` + hicolor PNG。托盘宿主已接入（macOS 菜单栏 / Windows 通知区域，菜单"显示主窗口 / 退出"），Linux 需 GTK/libappindicator 故不提供；逐功能平台矩阵与降级见 [docs/platform-support.md](docs/platform-support.md)（ADR-0011）。
- **供应商授权（应用级供应商 + 多选授权）**：模型页的供应商列表不再分内核——统一存在 `<配置目录>/providers.toml`（`ProviderBook`，首次读取合并旧 `providers/<kernel>.toml`），密钥引用统一 `ah/app/<id>`。表格操作列新增"授权"（钥匙图标）：弹出已安装智能体多选列表（当前内核预选），确定后由 `KernelService::authorize_provider` 把该供应商写入所选内核的原生配置，并逐个回报成功/失败；成功的授权记入 `providers.toml` 的 `authorized` 表，表格行内显示"已授权 N 个智能体"徽章（可点击，再次打开授权对话框并预选已授权的内核；原生供应商行不显示授权按钮）。会话启动仍按当前内核注入环境变量。
- **设置侧栏对齐 pi-harness**：220px 全高侧栏（左侧竖线、非圆角卡片），44px 头部（图标 + 13px 标题）、搜索行、分组标题（偏好 / 智能体 / 工作区，10px 小字）与底部版本页脚；条目 40px 高、16px 图标、激活态强调色底色与文字。
- **系统托盘**：`crates/app/src/tray.rs` 用 `tray-icon` 0.26 实现 macOS 菜单栏 / Windows 通知区域图标（内嵌 `tray-22.rgba` 与 macOS 模板图，无需运行时图像解码），菜单"显示主窗口 / 退出"、左键唤回窗口、主线程创建（macOS 要求）；Linux 不提供（GTK/libappindicator 会引入 C 依赖），降级见 [docs/platform-support.md](docs/platform-support.md)。
- **桌宠窗口**：`crates/app/src/pet_window.rs` + `ui/pet-window.slint`——选中资源包即显示浮动窗口，按 `pet.toml` 的状态行从精灵表裁帧播放（80ms 时钟，按 fps 步进），气泡显示本地化状态（空闲/思考中/工作中/等待/完成/出错），会话运行中自动切 `working`；可拖动（`set_position`）、可关闭；拖动位置持久化（`pet_position`，节流写入），下次打开回到原处；设置页新增"显示桌宠"开关（持久化 `pet_visible`），关闭窗口即关掉该开关而非取消资源包，删除当前包时隐藏。macOS 通过 `platform.rs` 把窗口层级提到浮动层级（窗口注册后延迟重试，实测 `raised=1`），Windows/Linux 为普通窗口（已登记在 platform-support）。
- **命令面板与全局快捷键**：`⌘K` 打开命令面板（页面跳转 + 新建会话/主题/市场/桌宠动作，输入即筛选、Enter 执行首项、Esc 关闭）；`⌘W` 关闭最上层浮层或回到会话页；`Esc` 逐层关闭浮层；快捷键可在 设置 → 快捷键 重新录制并即时生效。
- **内核能力驱动的空态**：模型页"模型"Tab 在当前内核不支持模型目录时显示说明并禁用"刷新目录"（`model-catalog-supported`）；启动时即按当前内核同步能力（此前只在切换内核时同步）；实时语音与参考实现一致，均为"配置 + 密钥"（参考实现同样未接音频管线）。
- **设置 → 系统分组（诊断 / 关于）**：侧栏新增"系统"分组——诊断页显示内核状态/配置目录/日志目录并可一键打开，关于页显示版本、平台（`os/arch`）与配置目录；搜索时同样按标签过滤。
- **设置 → 配置文件**：列出配置目录（`settings.toml` / `providers.toml` / `prompts.toml` / 主题包 / 桌宠包 / 日志 / 运行日志），显示类型与大小，可"打开"（系统默认程序）或打开配置目录；目录优先排序，大小用整数运算格式化（无浮点转换）。
- **设置 → 备份**：`BackupStore` 端口 + `FsBackupStore`（递归复制，恢复时原子写并保留 `.bak`）+ `BackupService`；页面提供"导出到文件夹…/从文件夹恢复…"，恢复后同步刷新主题包、桌宠与配置文件列表；备份只含配置，密钥留在钥匙串（页面有说明）。
- **设置 → 开发者**：显示版本、平台、当前内核、配置/日志/项目目录，以及每个内核的探测结果（installed/missing、版本、可执行文件路径）；"重新探测内核"在工作线程重跑探测并刷新内核列表与状态栏。
- **设置 → 手动路径**：为任意内核指定可执行文件（`kernel_paths` 持久化在 `settings.toml`），适配器新增 `set_executable_override`（Pi 与通用 CLI 都支持，覆盖项优先于 PATH / 常见安装目录搜索，路径不存在则回退自动探测）；保存后立即重新探测该内核，启动时在首次探测前应用。附单元测试验证"覆盖优先、清除回退"。
- **设置 → 更新**：`UpdateSource` 端口 + `GitHubReleases`（reqwest rustls，8s 超时、带 UA）+ `UpdateService`（版本比较忽略 `v` 前缀与预发布后缀）；页面显示当前版本、检查结果（"发现新版本 / 已是最新版本 / 检查失败"）并可打开发布页。检查在工作线程执行，离线或 404 只报错不阻塞界面。
- **远程主机暂缓**：参考实现的"设置 → 远程"（配对远程主机 + 远程会话控制）需要远程协议与配对鉴权，仓库内无服务端与规范，已按评估记录暂缓（requirements §2.2）。命令面板新增跳转到全部设置子页（备份 / 配置文件 / 诊断 / 关于 / 开发者 / 手动路径 / 更新）。
- **回归守卫（新增单测）**：① 根组件声明的每个 `callback` 都必须在 `wiring.rs` 有 `on_*` 处理器（当前 115 个全覆盖，防止死回调）；② 内嵌托盘图标必须是 22×22 RGBA 且模板图像素为纯黑；③ 桌宠窗口标题匹配是精确匹配（区分大小写），跨平台可测。
- **桌宠状态细化**：新增 `ChatHub::is_thinking`（思考块流式输出时置真），桌宠窗口据此在「思考中 / 工作中 / 空闲」间切换；platform-support 新增"验证状态"表（哪些平台实机跑过、哪些仅 CI `cargo check`，以及本机为何无法交叉校验 Windows：`ring` 的 build script 需要 MSVC 工具链）。
- **会话搜索**：会话侧栏新增搜索框（大小写不敏感，按标题过滤），过滤后仍保留原始历史索引（点击结果能继续正确恢复会话）；无匹配时显示"没有匹配的会话"。纯过滤逻辑 `filter_sessions` 带单元测试。
- **模型页升级（对齐参考实现的模型表格）**：模型 Tab 改为带表头的表格——提供商 / 模型（ID + 名称）/ 协议 / 能力（推理 · 视觉）/ 上下文（1.0M 这类格式化），顶部新增模型筛选框与目录更新时间；`ModelInfo` 扩展 `reasoning` / `vision` / `context_window`，Pi 适配器从 `get_available_models` 解析（真机验证：`deepseek-flash · reasoning=true vision=true ctx=1048576`）。行构建与筛选抽成纯函数 `model_rows`，带单元测试。
- **模型页编辑（对齐参考实现）**：模型 Tab 新增「新建模型」按钮与行内编辑/删除（仅内核支持可编辑注册表时显示，Pi 支持）。表单含提供商 / 模型 ID / 名称 / 协议 / 上下文 / 最大输出 + 推理、视觉开关；保存写入 `models.json`（保留 `thinkingLevelMap` 等内核键），随后刷新模型目录。文案中英，表单状态行回报成功/失败原因。
- **模型页补齐（对齐参考实现）**：模型表新增「可见」开关（GoldSwitch）与「更新时间」列（编辑后记录时间，按相对时间显示），元数据存在 `settings.toml` 的 `model_meta`；提供商表新增「能力」列（该提供商模型目录里推理/视觉能力的并集）。
- **手动压缩上下文（对齐参考实现）**：端口新增 `KernelSession::compact`（Pi 发送 `{"type":"compact"}`），事件模型新增 `CompactionStarted` / `CompactionFinished`（此前压缩事件被丢弃），ChatHub 暴露压缩状态；composer 新增压缩按钮、命令面板新增「压缩上下文」，状态栏显示"正在压缩上下文… / 上下文已压缩"。压缩状态用枚举状态机表示并带单测。
- **完成提示音（对齐参考实现）**：设置新增 `sound_enabled`（默认开），通用页新增「完成提示音」开关；回合结束时按平台调用系统提示音（macOS `afplay` / Windows `powershell beep` / Linux `paplay`→`aplay`→终端响铃），不引入音频库（避免 C 依赖），缺少播放器时仅记 debug 日志。会话轮询里把压缩进度与桌宠状态抽出 `sync_chat_signals`（函数长度门禁）。
- **Git 新建分支（对齐参考实现）**：端口/服务新增 `current_branch` 与 `create_branch`（`git checkout -b`，先校验分支名：非空、无空白、不以 `-` 开头，非法名不触碰 git）；Git 页显示当前分支并提供「新建分支」输入框，成功后刷新 Git 视图并回报状态。
- **导出会话（对齐参考实现）**：composer 新增导出按钮、命令面板新增「导出会话」；`render_markdown` 把用户/助手/思考/工具/错误块渲染为 Markdown（思考折叠、工具代码块、错误引用块），经系统保存对话框写入文件（原子写），空会话给出提示。渲染逻辑带单测。
- **图片附件（对齐参考实现）**：composer 新增「添加图片」按钮（系统文件选择器，png/jpg/gif/webp）→ 读文件、base64 编码、按扩展名推断 MIME，挂到下一次提问上并在输入框上方显示图片名芯片（可一键清除）；发送时把 `images` 一起交给内核（Pi 发送 `{"type":"prompt","images":[...]}`），不支持图片的内核会明确报错而不是静默丢弃。`image_mime` 带单测。
- **完整历史（对齐参考实现）**：会话侧栏新增「完整历史」按钮，读取所选会话的持久化 JSONL 并只读展示全部消息（用户 / 助手 / 工具，助手消息里的工具调用显示为 `🔧 name`，思考块跳过）。端口/服务新增 `session_transcript`，Pi 适配器解析会话日志，带单测；空会话给出提示。
- **M0 已完成**：分层骨架、主界面、CI 矩阵。
- **M0/M1 已完成**：分层骨架、主界面、CI 矩阵；内核 RPC 会话、供应商切换写入器、keyring 密钥、设置页。
- **M2 已完成**：对话工作区——会话启动/中断/恢复、流式渲染（文本增量/思考/工具卡片）、会话历史列表、模型与思考等级选择、可测试视图模型。修复：恢复会话此前未真正传给内核（始终 --no-session），现在以 `--session <文件>` 续写原会话；新增"副本"（pi --fork 分叉会话）与"重试"（重发上一条提问）。
- **M2 修复记录**：
- **M3 已完成**：文件页（目录浏览器 + 文本编辑器，脏标记与保存）与 Git 页（变更/diff/暂存/提交/历史）；编辑器为纯文本；文件页新增“预览”模式，基于 syntect 做只读语法高亮（关键字/字符串/数字/注释/函数名分类着色，最长 5000 行）。
- **M4 补充**：运行 Trace 详情已补齐（JSONL 中 trace 字段 + 详情面板）。
- **P2-12 第一刀：工具白名单**：设置页可配置逗号分隔的工具白名单（pi `--tools`），持久化在 settings.json，新建/恢复/副本/从检查点恢复的会话都会带上。
- **P2-11 第一刀：检查点**：会话页新增检查点条——"存检查点"手动快照当前会话文件，且每次成功回合后自动快照；列表可"从此恢复"（用 pi --fork 从快照分叉新会话）。存储在 `<配置目录>/checkpoints/`（快照 + index.json，原子 + 备份）。
- **修复：pi RPC `response` 记录的 `data` 字段此前被丢弃，模型目录恒为空；现已透传，实测真实 pi 返回模型列表（附 `-- --ignored` 真机测试）。
- **P2-14 第一刀：运行对比**：控制台新增"运行对比"Tab——A/B 两个下拉选择运行（标签为 起始时间 · 状态），左右并排显示两份运行详情（起止/状态/内核/目录/回复/花费）。顺带修复：运行详情此前用倒序行号直取顺序缓存，点"最新一条"会显示最旧一条的详情。
- **会话页补充**：运行中发送的提示词进入队列（⌘+Enter 提示），当前轮结束后自动逐条发送；"附件"按钮经系统文件选择器（rfd）把文件路径以 `@路径` 插入输入框；语音输入暂缓。
- **UI 对齐 4/4：Harness 控制台**：导航新增"控制台"页，18 个 Tab（概览/运行/运行详情/运行树/运行对比/时间线/轨迹瀑布图/产物/策略/检查点/恢复/评估/诊断/项目/上下文/工具/会话/统计）。已实现：概览（运行次数/累计花费/检查点/提示词模板/内核状态）、运行（列表，点击进入运行详情）、运行详情、检查点（含恢复）、工具白名单（只读视图）、统计（平均单次花费）；其余 Tab 显示"该视图暂未实现"。随语言切换更新 Tab 文案与汇总。
- **UI 对齐 3/4：会话页重构**：左侧项目树（项目节点 + 会话分组列表，点击会话即选中，可继续/分叉），输入区内嵌模型选择器与思考级别选择器，右侧实时显示本轮会话累计令牌 ↑输入 / ↓输出（取自内核 agent_end usage）；检查点条、重试/中止保留。
- **模型页快捷预设**：提供商 Tab 顶部新增 ChatGPT / Claude / Gemini / 本地网关 四张预设卡（对照截图 3），点击预填名称与 Base URL 并跳到设置页供应商表单。
- **模型页快捷提供商卡片**（对照截图 3 顶部卡片行）：ChatGPT / Claude / Gemini / 本地网关 四张预设卡，点击自动填入设置页新建提供商表单（名称 + base URL）并跳转。
- **控制台 策略/评估/诊断 Tab**：策略（花费上限、工具白名单、内核状态）、评估（成功/失败、成功率、平均耗时、平均花费、样本数）、诊断（内核状态、项目/配置/日志目录）。控制台 18 个 Tab 中仅剩 轨迹瀑布图 与 产物 两项暂未实现。
- **设置功能落地（全内核通用）**：① "新会话默认设置"真实生效——默认工具预设（全部工具 / 遵循工具白名单）持久化并接入每次会话启动参数；② "跟随系统"语言真实检测系统 locale（sys-locale，无显式语言时自动中/英）；③ 程序光圈=聊天面板柔光晕+强调边框、屏幕光圈=背景藕粉色调，输入框火焰=强调边框，均随开关实时生效并持久化；④ 快捷键页从占位变为真实清单（Enter 发送 / ⌘+Enter 队列 / Shift+Enter 换行 / Esc 终止，自定义热键标注暂未开放）。同时修复 GUI 启动 PATH 受限导致的内核检测问题（统一显式探测 ~/.local/bin、homebrew、pnpm、fnm、cargo 等目录）。
- **设置补全：主题页 + 更多菜单顺序真实可用**：主题页新增 5 色强调色选择（藕紫/蓝/绿/橙/玫红），点击实时切换全局强调色并持久化；"更多菜单顺序"页提供左侧导航栏入口显示开关（控制台/模型/提示词/子智能体），持久化。实时语音/桌宠/资源市场仍为占位（需系统能力或后端服务）。
- **界面打磨**：控制台 Tab 改为参考图的竖排双字样式；消息气泡限宽（最大 760px）更接近聊天形态；应用图标三选卡名称随语言切换；通用 CLI 内核的检测状态显示版本号。
- **供应商管理全内核化**：添加/启用/测试/删除供应商不再针对单一内核——每个内核有独立的供应商集（统一存储，密钥照旧只进 keyring）；启用后按内核约定注入环境变量（Claude Code→ANTHROPIC_*，Codex→OPENAI_*，Gemini→GEMINI_API_KEY，DeepSeek→DEEPSEEK_*，Kimi→MOONSHOT_*，MiniMax→MINIMAX_*，Grok→XAI_*，其余默认 OPENAI_*），会话启动时自动携带；Pi 内核仍额外写原生 models.json。同时修复 GUI 启动时 `PATH` 受限导致检测不到 CLI 的问题（显式探测 ~/.local/bin、homebrew、pnpm、fnm 等目录）。
- **14 内核切换**：新增通用 CLI 内核适配器（crates/adapters/generic）——13 个内核注册进注册表（后续新增 StepCode 后为 14 个），设置页可检测安装状态并一键切换；无头会话以子进程运行 CLI 并逐行回传文本增量，沿用统一事件模型（运行历史/控制台/预算/检查点通用）。pi 保持 RPC 完整能力（流式思考/工具卡片/用量/模型目录）。
- **控制台补全：轨迹瀑布图 + 产物**：内核事件流现在记录每个工具调用的起止偏移与耗时（domain 新增 ToolSpan；RunRecord 新增 tool_spans/artifacts 字段，随运行落盘）。轨迹瀑布图 Tab：下拉选择一次运行，按时间比例绘制每个工具调用的条形（成功紫/失败红，标注耗时）；产物 Tab：列出该运行期间创建/修改/删除的文件，点击直接在文件页打开编辑器。控制台 18 个 Tab 全部落地。
- **1:1 复刻第三步：控制台视觉与数据打通**：控制台页新增标题行（状态圆点 + HARNESS 控制台 / 由 Pi Agent Harness 驱动 + 刷新按钮）；Tab 改为圆角选中框样式；概览空态显示 "∿ Harness 状态暂不可用 / 启动或继续该会话，然后刷新 Inspector"；模型目录刷新后缓存到 AppState，提供商表"协议/模型数"列由目录数据填充（ModelInfo 新增 api 字段）；应用图标/程序光圈/屏幕光圈/输入框火焰效果持久化到 settings.json。
- **1:1 复刻第三步：设置页**（对照截图 4/5）：子导航加 搜索设置（按当前语言实时过滤导航项）、偏好区补 实时语音/快捷键/更多菜单顺序/主题/桌宠/资源市场（点击显示"暂未实现"）、底部版本号；通用页改为卡片行式布局——语言（跟随系统/中文/English 下拉）、主题（柔和浅色/深色 下拉）、我的名称/助手名称（右对齐输入）、应用图标三选卡（经典/大明/量子）、程序光圈/屏幕光圈/输入框火焰效果 开关（应用图标与光圈为界面态，不持久化）；AI 页改为行式布局——默认思考级别/自动压缩上下文/预留与保留令牌/自动重试/最大重试次数（写入真实 pi settings.json 键不变）+ "新会话默认设置"卡片（默认工具预设/权限模式/智能体模式，界面态）。
- **1:1 复刻第二步：模型页提供商表格**（对照截图 3）：页头新增 筛选提供商搜索框（按名称/URL/ID 实时过滤）、账号打码切换、新建提供商按钮（跳设置表单）；提供商列表改为表格——名称（字母头像 + 名称 + URL）/ 协议 / 模型数 / 标识（打码 pill：已配置（钥匙串）/（命令表达式）/未配置密钥）/ 更新时间（新增 ProviderProfile.updated_at 持久化，显示"N 天前"相对时间）/ 网关（Switch 启用开关，原生只读）/ 操作（⚡测试 ✎编辑 ⧉复制 🗑删除）；MCP 列保留为右侧卡片。
- **1:1 复刻第一步：全局主题 + 会话页重排**（对照参考截图 1）：默认浅色藕紫主题（白卡片 + 细边框 + 柔紫强调色，深色主题仍可切换）；左侧改为图标导航栏（会话/文件/Git/运行/模型/控制台/提示词/子智能体 + 底部主题与设置）；会话页左侧栏：✎新建会话 + ⟳恢复/🗂分叉 快捷图标、工作区/工具 切换卡、"会话"区（空状态 💬 暂无会话 + 引导文案）与项目行；聊天面板：圆角消息卡片、悬浮圆角输入卡（＋附件 / ☑提示词 / 🛡工具 / ⏱检查点 / 预算占用 / 模型与思考选择器 / 🎙占位 / 圆形发送按钮）、快捷键提示行（Enter 发送 · ⌘+Enter 加入队列 · Shift+Enter 换行 · Esc 终止）、底部状态栏（内核 · 状态 ↻ ■ ↑令牌 ↓令牌）。
- **控制台 Tab 扩充**：新实现 运行树（按项目分组的运行列表，点击查看详情）、时间线（按运行时长比例的条形图）、会话（项目→会话树）、项目（目录/会话数/运行数汇总）、上下文（会话状态/令牌/花费/白名单汇总）；"恢复"Tab 复用检查点恢复视图。未实现 Tab 只剩 轨迹瀑布图/产物/策略/评估/诊断。
- **模型页补充（对齐截图细节）**：模型 Tab 显示目录刷新时间（UTC）；供应商列表新增打码的密钥来源标识（已配置（钥匙串）/（命令表达式）/未配置密钥），永不显示明文。
- **UI 对齐 2/4：模型页重构**：导航新增"模型"页，三个 Tab：提供商（供应商列表 + 启用开关 + 复制副本按钮 + MCP 服务器列）、模型（"刷新目录"按钮经内核 RPC 临时会话读取 pi `get_available_models`，表格展示 provider/模型 ID/名称）、用量与额度（近 50 条运行费用汇总 + 预算上限编辑 + 各运行费用行）。
- **UI 对齐 1/4：设置页重构**：设置页改为子导航结构（偏好：通用/AI/提供商；智能体：指令/子智能体；工作区：项目与日志）。通用页：语言切换、深浅主题（实时生效并持久化）、我的名称/助手名称。AI 页对照 pi 官方 settings schema 真实键名：默认思考级别（defaultThinkingLevel）、自动压缩上下文（compaction.enabled）、预留/保留令牌数（reserveTokens/keepRecentTokens）、自动重试（retry.enabled/maxRetries），"保存更改"写入 `~/.pi/agent/settings.json`（原子+备份，其余键保留），"重新加载"从内核回读。
- **日志落盘**：tracing 日志同时写入 `<配置目录>/logs/app-<日期>.log`（与 stderr 双写，§2.3 非功能需求），设置页新增"打开日志目录"按钮（open/explorer/xdg-open）。
- **安全修复**：原生供应商的非机密 apiKey 表达式（`!command` / `$ENV`）在导入/启用时原样保留并写回 models.json，不再被 `$AH_PROVIDER_*` 空引用覆盖；明文密钥仍绝不落盘（keyring 路径不变）。同时实现编辑器外部修改检测：文件被外部改动时自动重载（未编辑时）或提示保存将覆盖（已编辑时）。
- **P1.5 提前交付：Agents（子智能体定义）管理**：新增 Agents 页——列出内核 `agents/*.md` 定义（名称 + 描述），支持查看/编辑/新建/删除（frontmatter 解析与写回，名称校验防路径逃逸，原子写 + 备份）。
- **P1.5 提前交付：提示词管理**：新增"提示词"页——模板（名称 + 内容）的增删改查，持久化在 `~/.agent-harness/prompts.json`（原子写 + 备份），点"编辑"一键填入会话输入框并发送。
- **P1.5 提前交付：MCP 服务器管理**（原 P2-15，配置管理类）：设置页新增 MCP 列——列出 `~/.pi/agent/mcp.json` 中的服务器（名称 + 传输命令/URL），支持添加（输入名称 + 命令或 URL，自动识别 stdio/HTTP）与删除，写入原子 + 备份、无关键保留。
- **M3 补充**：设置页新增项目切换——输入目录路径即可切换工作区（校验目录存在），文件/Git/会话历史随之刷新，切换后需新建会话。
- **P2-14 第二刀：运行重放**：运行详情（Runs 页与控制台详情 Tab）新增"重放"按钮——从该运行记录取原始提示词，新开会话自动发送；未记录提示词的运行给出提示。另修复点击运行行时详情错位（索引顺序反了，点最新显示最旧）。
- **记住上次项目**：切换项目后写入 settings.json（last_project），下次启动若目录仍存在则自动恢复（AH_PROJECT_DIR 环境变量优先；目录消失则回退默认）。
- **M5 进行中**：panic 日志（`~/.agent-harness/panic.log`）、Git diff 按行着色、发布打包 CI（`release.yml`：macOS .app zip + dmg、Windows NSIS 安装包、Linux deb/裸二进制，含 aarch64 与 armv7 交叉编译）、中英 i18n（设置页可切换语言，持久化到 `settings.json`；导航/按钮/标题/占位符与会话状态随语言切换，操作状态消息（保存/提交/暂存/检测等）也随语言切换；内核返回的原始错误文本保持原文）已合入；待做：系统托盘（酌情暂缓——需要与各平台事件循环深度集成，风险大于当前收益）。
- **M4 已完成**：运行历史（JSONL 记录于 `~/.agent-harness/runs.jsonl`，`AH_CONFIG_DIR` 可覆盖），每次提问记录一条运行（开始/完成/失败/中断、内核、模型、工作目录），"运行"页可查看最近 50 条；每条记录带简要 Trace（用户提问 + 助手回复摘录 ≤400 字），点击行可在右侧详情面板回看。
