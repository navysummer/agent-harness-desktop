# agent-harness-desktop

跨平台跨架构的智能体驾驶舱桌面应用（Windows / Linux / macOS × x86 / x86_64 / arm64 / arm32），Rust + Slint 原生实现。

- **UI 与功能形态**参考 [pi-harness](https://github.com/wangmiaozero/pi-harness)（工作区、会话、文件、Git、运行历史）
- **供应商配置管理**参考 [cc-switch](https://github.com/farion1231/cc-switch)（预设模板、一键切换、写入内核原生配置文件）
- **差异化**：内核可插拔——默认 Pi，可在设置里切换为其他智能体（Claude Code、Codex…）

## 文档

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
  services/     应用层：内核注册表、供应商切换用例
  app/          UI 层：Slint 视图 + composition root
```

依赖方向与硬性规则见 [architecture.md](docs/architecture.md)。

## 状态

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
- **pi-harness UI 对齐 4/4：Harness 控制台**：导航新增"控制台"页，18 个 Tab（概览/运行/运行详情/运行树/运行对比/时间线/轨迹瀑布图/产物/策略/检查点/恢复/评估/诊断/项目/上下文/工具/会话/统计）。已实现：概览（运行次数/累计花费/检查点/提示词模板/内核状态）、运行（列表，点击进入运行详情）、运行详情、检查点（含恢复）、工具白名单（只读视图）、统计（平均单次花费）；其余 Tab 显示"该视图暂未实现"。随语言切换更新 Tab 文案与汇总。
- **pi-harness UI 对齐 3/4：会话页重构**：左侧项目树（项目节点 + 会话分组列表，点击会话即选中，可继续/分叉），输入区内嵌模型选择器与思考级别选择器，右侧实时显示本轮会话累计令牌 ↑输入 / ↓输出（取自内核 agent_end usage）；检查点条、重试/中止保留。
- **pi-harness UI 对齐 2/4：模型页重构**：导航新增"模型"页，三个 Tab 对照截图：提供商（供应商列表 + 启用开关 + 复制副本按钮 + MCP 服务器列）、模型（"刷新目录"按钮经内核 RPC 临时会话读取 pi `get_available_models`，表格展示 provider/模型 ID/名称）、用量与额度（近 50 条运行费用汇总 + 预算上限编辑 + 各运行费用行）。
- **pi-harness UI 对齐 1/4：设置页重构**：设置页改为子导航结构（偏好：通用/AI/提供商；智能体：指令/子智能体；工作区：项目与日志）。通用页：语言切换、深浅主题（实时生效并持久化）、我的名称/助手名称。AI 页对照 pi settings.schema.json 真实键名：默认思考级别（defaultThinkingLevel）、自动压缩上下文（compaction.enabled）、预留/保留令牌数（reserveTokens/keepRecentTokens）、自动重试（retry.enabled/maxRetries），"保存更改"写入 `~/.pi/agent/settings.json`（原子+备份，其余键保留），"重新加载"从内核回读。
- **日志落盘**：tracing 日志同时写入 `<配置目录>/logs/app-<日期>.log`（与 stderr 双写，§2.3 非功能需求），设置页新增"打开日志目录"按钮（open/explorer/xdg-open）。
- **安全修复**：原生供应商的非机密 apiKey 表达式（`!command` / `$ENV`）在导入/启用时原样保留并写回 models.json，不再被 `$AH_PROVIDER_*` 空引用覆盖；明文密钥仍绝不落盘（keyring 路径不变）。同时实现编辑器外部修改检测：文件被外部改动时自动重载（未编辑时）或提示保存将覆盖（已编辑时）。
- **P1.5 提前交付：Agents（子智能体定义）管理**：新增 Agents 页——列出内核 `agents/*.md` 定义（名称 + 描述），支持查看/编辑/新建/删除（frontmatter 解析与写回，名称校验防路径逃逸，原子写 + 备份）。
- **P1.5 提前交付：提示词管理**：新增"提示词"页——模板（名称 + 内容）的增删改查，持久化在 `~/.agent-harness/prompts.json`（原子写 + 备份），点"编辑"一键填入会话输入框并发送。
- **P1.5 提前交付：MCP 服务器管理**（原 P2-15，配置管理类）：设置页新增 MCP 列——列出 `~/.pi/agent/mcp.json` 中的服务器（名称 + 传输命令/URL），支持添加（输入名称 + 命令或 URL，自动识别 stdio/HTTP）与删除，写入原子 + 备份、无关键保留。
- **M3 补充**：设置页新增项目切换——输入目录路径即可切换工作区（校验目录存在），文件/Git/会话历史随之刷新，切换后需新建会话。
- **记住上次项目**：切换项目后写入 settings.json（last_project），下次启动若目录仍存在则自动恢复（AH_PROJECT_DIR 环境变量优先；目录消失则回退默认）。
- **M5 进行中**：panic 日志（`~/.agent-harness/panic.log`）、Git diff 按行着色、发布打包 CI（`release.yml`：macOS .app zip + dmg、Windows NSIS 安装包、Linux deb/裸二进制，含 aarch64 与 armv7 交叉编译）、中英 i18n（设置页可切换语言，持久化到 `settings.json`；导航/按钮/标题/占位符与会话状态随语言切换，操作状态消息（保存/提交/暂存/检测等）也随语言切换；内核返回的原始错误文本保持原文）已合入；待做：系统托盘（酌情暂缓——需要与各平台事件循环深度集成，风险大于当前收益）。
- **M4 已完成**：运行历史（JSONL 记录于 `~/.agent-harness/runs.jsonl`，`AH_CONFIG_DIR` 可覆盖），每次提问记录一条运行（开始/完成/失败/中断、内核、模型、工作目录），"运行"页可查看最近 50 条；每条记录带简要 Trace（用户提问 + 助手回复摘录 ≤400 字），点击行可在右侧详情面板回看。
