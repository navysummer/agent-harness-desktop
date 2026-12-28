# Agent Harness Desktop — 需求梳理与开发计划（待确认稿）

> 参考：两款公开驾驶舱/配置管理产品的形态（UI 骨架与配置管理方式；正文以"参考产品"指代）
> 技术底座：Rust + Slint（原生渲染，无 Electron / 无 WebView）
> 目标平台：Windows / Linux / macOS × x86、x86_64、arm64（Linux 另含 arm32，见"限制"一节）

---

## 一、两个参考项目的定位拆解

| | 参考产品 A（UI 形态） | cc-switch |
|---|---|---|
| 本质 | Pi Coding Agent 的桌面运维超集：工作台 + 可观测 + 治理 + 多 Agent 编排，Pi 本体仍在底层跑 agent loop | 各家 CLI 编码智能体的"供应商切换器"：一键改写各工具的原生配置文件（JSON/TOML），统一管理 MCP / Skills / 提示词 |
| 技术栈 | Electron + Vue3 | Tauri 2（Rust + WebView） |
| 对本项目的意义 | 提供 UI 信息架构与功能清单（工作区/会话/文件/Git/运行历史/设置） | 提供"供应商配置"的交互范式：预设模板、增删改查、一键切换、写入内核原生配置 |

**本项目的组合公式**：参考产品的界面与功能骨架 + cc-switch 的配置管理能力 + **可切换的内核抽象**（参考产品只能跑 Pi，我们做成内核可插拔，默认 Pi）。

---

## 二、功能需求

### 2.1 核心概念

- **内核（Kernel）**：一个具体的智能体运行时（Pi、Claude Code、Codex、Gemini CLI……）。本应用不自己实现 agent loop，而是作为"驾驶舱"启动/驱动/观测外部智能体 CLI 进程，与"内核拥有执行"的哲学一致。
- **内核适配器（Kernel Adapter）**：每个内核一份适配器，负责：
  1. 以统一协议 spawn 内核进程（stdin/stdout JSONL 事件流）；
  2. 会话的生命周期（新建 / 恢复 / 中断）；
  3. 把各家差异翻译成统一的 UI 事件模型（文本增量、思考、工具调用、文件变更）；
  4. 声明自己的配置文件位置与格式，供供应商切换器写入。
- **供应商配置（Provider Profile）**：cc-switch 式——名称、base URL、API Key、模型、备注；每个内核一套供应商列表；"一键切换"= 原子写入该内核的原生配置文件（写入前备份、只改关键字段不动其余设置、写入后可选触发内核重启）。

### 2.2 功能分期

**P0 — 跑起来的最小闭环（第一个可用版本）**

1. **主界面骨架**：左侧导航（会话 / 文件 / Git / 运行 / 设置），顶部当前项目（工作目录）选择，暗/亮主题。
2. **默认内核 Pi 接入**：spawn Pi CLI、流式对话（文本增量 + 思考 + 工具调用卡片）、新会话、恢复会话、中断。
3. **内核切换设置页**：列出已检测到的内核（扫描 PATH 与常见安装位置），选择"当前内核"，显示每个内核的检测状态与版本；未安装的给出安装指引。
4. **供应商管理（cc-switch 式）**：
   - 每个内核独立的供应商列表；预设模板（如 Pi/Claude 官方、各类 OpenAI 兼容中转）+ 自定义；
   - 添加 / 编辑 / 删除 / 复制 / 拖拽排序；
   - 一键"启用"：原子写入该内核原生配置（先备份），只改地址/密钥/模型等关键字段；
   - 连通性检测（发一条最小请求验证 base URL + Key）；
   - API Key 存系统钥匙串，不在明文配置里落盘。
5. **会话管理**：按项目浏览历史会话列表、搜索、删除、恢复进对话。

**P1 — 工作台完整形态（对标参考产品的日常主力功能）**

6. 文件面板：目录树 + 只读预览 → 文本编辑器（语法高亮、行号、查找、显式保存、外部修改冲突保护）。
7. Git 面板：状态、diff 查看、历史列表、暂存与提交（含 AI 生成提交信息可选）。
8. 运行历史（Runs）：每次内核运行的记录（起止、工具调用序列、token/耗时），可回看详情（Trace）。
9. 会话内模型 / 思考等级 / 工具选择，上下文压缩入口。
10. 系统托盘（后台会话状态）、开机不自动启动但记住上次项目。

**P2 — 参考产品的高级能力（逐个评估，默认裁剪）**

11. Checkpoints / Recovery（恢复点、fork、重试）。
12. Policy / Budget（工具权限、花费上限）。
13. 多 Agent（Agent Teams / 任务 DAG / git worktree 隔离）。
14. Evaluation / Replay / Run Compare。
15. MCP 服务器管理、Skills 管理、提示词管理（cc-switch 的扩展功能对齐项，放这里因为它们本质是"配置管理"而非"内核能力"，也可以提前到 P1.5）。

> **已确认（2026-12-24）**：P2 功能全部保留在 roadmap（不承诺排期）；MCP / Skills / 提示词管理归入 P2。3.2 节的 9 个补充依赖全部通过。

**P2 评估记录**：
- 11 Checkpoints / Recovery：第一刀已交付（2026-12-25，快照 + 恢复 + 自动快照）。
- 12 Policy / Budget：第一刀已交付（工具白名单、预算上限）。
- 14 Evaluation / Replay / Run Compare：第一、二刀已交付（运行对比 A/B、运行重放；Trace 回放源为 JSONL 运行记录，查询需求出现前不引入 SQLite——见 3.2 依赖 9）。
- 15 MCP / Skills / 提示词管理：已提前至 P1.5 交付（MCP、提示词、Agents 定义管理）。
- 13 多 Agent（Teams / DAG / worktree 隔离）：**第一刀已交付（2026-12-28）**——多内核并行会话编排
  （`ah-domain::orchestration` + `ah-services::OrchestrationService` + 界面「编排」页）：
  一个计划由若干独立任务组成，每个任务自带内核与提示词（一个计划可跨内核），一线程一任务并行执行，
  可勾选 **worktree 隔离**（每任务独立 `git worktree` + `ah/<plan>/<task>` 分支，落在配置目录 `worktrees/` 下）。
  已补：任务间依赖（DAG，`depends_on` + 拓扑校验 + 上游输出注入下游提示词）。
  已补：自动合并（`merge_task`/`merge_plan`，冲突时还原仓库并列出文件）。
  已补：角色与团队计划（内置 4 角色提示词 + 一键生成 规划 → 实现 → 审查 ∥ 测试 的 DAG）；
  计划级花费上限（`max_cost_usd`，超限后剩余任务不再启动）；单任务重跑（保留其余任务结果）。
  已补：review → fix 循环（`VERDICT: FAIL` 触发派生计划重跑，受 `fix_rounds` 限轮）。
  未做：自动仲裁/自动合并冲突（仍由人或轮数上限决定何时停）。
- **远程主机（参考实现设置 → 远程）**：**已交付（2026-12-28）**——配对远程主机（名称 + 地址 + 配对令牌）
  与远程会话控制。远程协议与服务端均已落地：`ah-remote-server`（纯 std HTTP/1.1，随主程序以
  `agent-harness --remote-serve` 发布，或在 设置 → 系统 → 远程 一键启动），客户端 `ah_infra::HttpRemoteClient`，
  页面在 设置 → 系统 → 远程（配对 / 健康检查 / 会话列表 / 远端提示词）。
  已补：远端提示词流式输出（`stream: true` → NDJSON，界面增量显示）。
  已补：远端文件传输（列目录 / 读 / 写，文本 + 令牌鉴权）。
  已补：二进制文件传输（`/v1/blob`，base64，上限 8 MiB）与远端目录白名单（`remote_roots` / `AH_REMOTE_ROOTS`）。
  已补：白名单同时约束 `/v1/prompt` 与 `/v1/sessions` 的 `cwd`。
  未做：内核进程自身的文件权限限制（需部署层受限账号），见 ADR-0013。

### 2.3 非功能需求

- 单个原生二进制，冷启动 < 1s，空闲内存显著低于 Electron 方案（Slint 的核心卖点之一）。
- 平台矩阵 CI 构建：`x86_64-pc-windows-msvc`、`aarch64-pc-windows-msvc`、`x86_64-apple-darwin`、`aarch64-apple-darwin`、`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`、`armv7-unknown-linux-gnueabihf`。
- 密钥只进钥匙串；配置写入全部原子（临时文件 + rename）+ 单份备份。
- 中英文界面（Slint 内置翻译机制，不需要额外 i18n 库）。
- 崩溃/panic 日志落盘，设置页一键打开日志目录。

### 2.4 明确的限制（先说清楚）

1. **内核依赖外部运行时**：Pi 等 Node 系内核需要 Node.js。本应用"跨架构"指应用自身；内核能否在该架构上跑取决于内核自己。**arm32 Linux 上 Node.js 官方支持很弱**，因此 arm32 目标定位为：应用本体可运行，Pi 内核在该架构上属于"尽力而为"（会在内核检测里明确标注）。
2. **各内核能力不一致**：统一事件模型只覆盖交集（文本/思考/工具调用/文件变更），各家独有能力（如 Pi 的 skills）在对应内核启用时才展示，避免为差集造抽象。
3. 参考产品的屏幕协作功能（屏幕共享 + 桌面操作）涉及屏幕捕获与输入注入，三平台权限模型差异极大，不在本次范围。

---

## 三、技术选型与需要你确认的补充技术栈

### 3.1 已定（你的要求）

| 选择 | 理由 |
|---|---|
| **Slint** | 声明式 UI，纯 Rust 工具链编译到原生，官方支持 Win/macOS/Linux + ARM 交叉编译（含 armv7），是少数能覆盖 x86→arm32 全矩阵的现代 GUI 方案 |
| **Rust** | 你指定；同时是跨架构单二进制的最佳载体 |

Slint 渲染后端用默认的 **winit + FemtoVG（软件/skia 可选）**，不引入 Qt 后端（授权与体积问题）。

### 3.2 需要你确认的补充依赖（每条都说明"为什么非加不可"）

| # | 库 | 干什么 | 为什么必须 / 备选 |
|---|---|---|---|
| 1 | **tokio**（+ tokio-process） | 异步运行时：管理内核子进程、并发读双管道（stdout/stderr）、流式事件解析、超时与取消 | spawn/流式 IO 用线程手写也能做，但取消、超时、多会话并发会很快失控；tokio 是 Rust 生态事实标准，纯 Rust 无 C 依赖，不伤交叉编译 |
| 2 | **serde + serde_json + toml** | 解析/生成各内核的 JSON/TOML 配置文件（cc-switch 模式的核心）、统一事件模型的序列化 | 操作 JSON/TOML 是本应用的一等公民，无合理替代 |
| 3 | **keyring** | API Key 写入系统钥匙串（Keychain / Credential Manager / Secret Service） | 密钥明文落盘是不可接受的安全短板；纯 Rust 接口，后端走各系统原生 API |
| 4 | **reqwest**（rustls 特性） | 供应商连通性检测、（P2）用量查询 | 需要 HTTPS 客户端；用 rustls 而非 openssl 是为了交叉编译不背 C 依赖 |
| 5 | **git CLI（子进程调用），不引入 git2** | Git 面板的状态/diff/提交 | `git2` 绑定 libgit2（C 库），arm32 交叉编译徒增风险；git CLI 在所有目标平台都存在，解析 `--porcelain` 输出足够 P1 使用。若后续要 worktree 深度集成（P2）再评估 git2 |
| 6 | **syntect** | 编辑器/预览的语法高亮 | 纯 Rust；tree-sitter 性能更好但要编 C/Cpp 源码，对 arm32 交叉编译不友好，先用 syntect |
| 7 | **notify** | 文件树与打开文件的磁盘变更监听（编辑器外部修改保护） | 轮询丑陋且费电，notify 是事实标准 |
| 8 | **tracing + tracing-subscriber** | 结构化日志（运行历史、崩溃排查都靠它） | 日志是 P1 Runs 功能的数据来源之一，标准选择 |
| 9 | **运行历史存储：JSONL 文件（每会话一文件），不引入 SQLite** | P1 Runs 记录 | 追加写 JSONL 零依赖、可 diff、可直接当 Trace 回放源；等 P2 的 Evaluation/Compare 出现查询需求再评估 SQLite（到时再单独找你确认） |

**不引入的**：Tauri（与 Slint 职责重叠）、Electron、Qt、任何数据库。

### 3.3 架构分层

```mermaid
flowchart TD
    UI["Slint UI（视图 + @tr i18n）"] <-- 回调/属性 --> CORE
    subgraph CORE["Rust core"]
        STATE["AppState / 项目与会话状态"]
        KS["KernelService（会话生命周期、事件流分发）"]
        CONF["ConfigService（供应商 profile、切换写入器）"]
        FS["FileService / GitService / RunLog"]
    end
    KS --> KA1["PiKernelAdapter"]
    KS --> KA2["ClaudeCodeKernelAdapter"]
    KS --> KA3["CodexKernelAdapter …"]
    KA1 --> P["pi CLI 进程 (Node)"]
    CONF --> W1["~/.pi 配置"]
    CONF --> W2["~/.claude/settings.json 等"]
    CORE --> KEY["keyring 钥匙串"]
```

适配器以 trait + 动态注册实现，"设置里切内核"本质是 `KernelService` 换当前适配器实例，UI 不感知差异。

---

## 四、开发计划（里程碑制，每个都可独立验收）

| 里程碑 | 内容 | 验收标准 |
|---|---|---|
| **M0 骨架**（先行） | 企业级分层 workspace（domain / ports / adapters / infra / services / app 六 crate，见 `docs/architecture.md`）、Slint 主窗口三栏布局、暗/亮主题变量、内核检测接线到状态栏、CI 矩阵（fmt+clippy+test+7 目标 check） | `cargo clippy -D warnings` 与 `cargo test` 全绿；三平台 CI 矩阵出 check 结果；窗口可导航、状态栏显示内核检测状态 |
| **M1 内核与配置**（核心差异化） | Kernel trait + Pi 适配器（spawn + JSONL 流解析）；内核检测与切换设置页；供应商管理全套（模板/增删改查/一键切换/备份/连通检测/keyring） | 能在设置里从 Pi 切到（已装的）Claude Code 并回到 Pi；切换供应商后 Pi 实际读到新配置；无网络也能完整管理配置 |
| **M2 对话工作区** | 流式渲染（Markdown、思考折叠、工具调用卡片、文件变更列表）、新会话/恢复/中断、模型与思考等级选择 | 与 Pi 真实跑通一轮含工具调用的编码任务，流式无卡顿 |
| **M3 文件与 Git** | 文件树 + 预览/编辑器（syntect、外部修改保护）；Git 状态/diff/历史/提交 | 在应用内完成"看 diff → 提交"闭环；外部改文件编辑器正确提示 |
| **M4 运行历史** | Runs 列表 + 单次运行 Trace 详情（JSONL 落盘 + 回看） | 重启应用后仍能回看之前的运行记录 |
| **M5 打磨与分发** | 中英 i18n、托盘、panic 日志、打包：dmg（arm64+x64）、NSIS exe（x64+arm64）、AppImage/deb（x64+arm64+armv7）；README 与截图 | CI 产出全矩阵安装包；x86 Linux/armv7 至少应用本体可启动（内核限制见 2.4） |

**顺序理由**：M1 放在最前（而非 M2 对话），因为内核切换 + 供应商配置是你这个项目区别于"又一个 Pi 前端"的立身之本，也最早能验证"配置写入器"这个最大风险点（各家配置文件格式差异大且随版本漂移）。

**风险与对策**：
- 内核 CLI 的非交互/JSONL 模式各家成熟度不同 → M1 只保 Pi 完整支持，其余内核标记"实验"，逐个补；
- 各家配置文件格式随版本漂移 → 写入器按"只改关键字段 + 原子写 + 备份"收敛爆炸半径；
- arm32 交叉编译：Slint 侧 OK，风险在 C 依赖，本选型已全部避开（rustls/syntect/git CLI/无 SQLite）。

---

## 五、决策记录（2026-12-24 已确认）

1. P2 功能（多 Agent Teams / Evaluation / Policy 预算等）：**保留**，不承诺排期。
2. 3.2 的 9 个补充依赖：**全部通过**（含 git CLI 方案与 JSONL 运行历史方案）。
3. MCP / Skills / 提示词管理：**放 P2**。

- 实时语音：配置项（适配器/协议/默认值/校验）已按 pi-harness 对齐；语音输入已接入——`capta` 采集（零 C 依赖）+ WebSocket 实时协议识别（ADR-0014）。四个适配器（openai-realtime / gemini-live / codex-live / doubao-realtime）均已接通。
