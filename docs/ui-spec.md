# UI / 主题 / 桌宠开发规范

> 本文是界面层的契约：布局与交互（§1）、主题令牌与主题包（§2）、桌宠资源包（§3）、平台矩阵（§0.3）。
> 任何界面改动都必须遵守这里；需要偏离时先改本文档并在 [architecture.md](architecture.md) §4 追加 ADR。

---

## 0. 总则

### 0.1 技术底座

- 纯 Rust + Slint（winit + FemtoVG 后端），不引入 WebView/Electron（ADR-0001）。
- 单一原生二进制，冷启动 < 1s；界面线程只做渲染，一切 IO 在 worker 线程完成。

### 0.2 界面线程规则

| 操作 | 允许位置 |
|---|---|
| 读缓存快照（`AppState::*`） | UI 线程 |
| 文件/钥匙串/进程/网络 | worker 线程，结果经 `slint::invoke_from_event_loop` 回到 UI |
| 内核版本探测 | worker 线程，且必须带超时（ADR-0009） |

### 0.3 平台矩阵

| 平台 | x86 (i686) | x86_64 | arm32 (armv7) | arm64 (aarch64) |
|---|---|---|---|---|
| Linux | ✅ | ✅ | ✅ | ✅ |
| Windows | ✅ | ✅ | ❌（无稳定 target） | ✅ |
| macOS | ❌（无 32 位运行时） | ✅ | ❌ | ✅ |

12 个组合中 9 个可构建，CI（`.github/workflows/ci.yml`）逐个 `cargo check`。
arm32 Linux 上应用本体可运行，但 Node 系内核属于"尽力而为"（见 requirements §2.4）。

字体按平台给出带回退的族名：macOS 宋体/苹方，Windows SimSun/雅黑，Linux Noto Serif CJK / DejaVu；
等宽字体同理（Menlo / Consolas / DejaVu Sans Mono）。

---

## 1. 布局与交互

### 1.1 骨架

- 左侧 56px 图标导航栏（会话 / 文件 / Git / 运行 / 模型 / 控制台 / 提示词 / Agents + 底部主题与设置）。
  导航入口可按"更多菜单顺序"页隐藏（控制台 / 模型 / 提示词 / 子智能体）。
- 图标统一由 `NavIcon` 组件绘制（24×24 viewBox 线性图标，1.7px 描边），
  导航栏与设置子导航共用同一套：**不使用 emoji**（emoji 不受主题控制且各平台字形不同），
  颜色只取 `Theme.icon` / `Theme.icon-active` 两个令牌。图标在 44px 药丸内水平垂直居中，
  药丸在 56px 轨道内左右各留 6px，因此视觉上居中而非贴左。
- 主区顶部为页面标题（会话页与控制台页无标题，直接进入工作区），内容区留白 24px（会话/控制台 12px）。
- 会话页：左侧项目与会话列表（新建 / 恢复 / 分叉），右侧聊天区；消息气泡最大宽度 760px。
- 输入区为悬浮圆角卡片：附件、提示词、工具白名单、检查点、预算环、模型与思考级别选择器、发送按钮。
- 底部状态栏：内核 · 状态 · 刷新 · 中止 · ↑输入令牌 · ↓输出令牌。

设置侧栏分组：偏好（通用 / AI / 提供商 / 实时语音 / 快捷键 / 更多菜单顺序 / 主题 / 桌宠 / 资源市场）、
智能体（指令 / MCP / 子智能体）、工作区（概览 / 项目与日志）、系统（更新 / 手动路径 / 开发者 / 备份 / 配置文件 / 诊断 / 关于）。
其中 MCP 与子智能体仅在当前内核支持时出现（docs/platform-support.md）。

### 1.2 组件规则

- 组件只消费 `Theme.*` 令牌，禁止硬编码颜色、圆角、字号（ADR-0007）。
- 文案全部走 `UiTexts`（`crates/app/src/text.rs`），中英两套，禁止在 `.slint` 里写中文以外的硬编码字符串
  （例外：纯符号/图标字形，如 `＋`、`⚡`）。
- 主按钮用 `RowButton { primary: true }`，开关统一用 `GoldSwitch`。
- 列表行点击进入详情，行内动作使用文本按钮，不做右键菜单（跨平台行为不一致）。

### 1.3 交互一致性

- `Enter` 发送；运行中 `⌘+Enter` 入队（当前轮结束后自动逐条发送）；`Shift+Enter` 换行；`Esc` 中止。
- 全局快捷键（可在 设置 → 快捷键 重新录制）：`⌘K` 打开命令面板（页面跳转与动作，Enter 执行首项），
  `⌘,` 打开设置，`⌘N` 新建会话，`⌘W` 关闭最上层浮层 / 回到会话页；`Esc` 逐层关闭浮层。
- 运行中禁止重复发送，队列提示显示待发条数。
- 切换项目后清空文件/差异/编辑器状态并提示"请新建会话"。
- 文件被外部修改：未编辑时自动重载，已编辑时提示"保存将覆盖外部更改"。
- 供应商密钥永不显示明文：列表只显示来源徽章（钥匙串 / 命令表达式 / 未配置）。

---

## 2. 主题令牌与主题包

### 2.1 模式

两种模式，**默认柔和浅色**（白卡片 + 细边框 + 柔紫强调色）；深色模式可随时切换，持久化在 `settings.toml` 的 `dark_theme`。

### 2.2 令牌表

所有令牌由主题包提供，UI 只读 `Theme.*`（`crates/app/ui/theme.slint`）：

| 分类 | 令牌 | 说明 |
|---|---|---|
| 表面 | `background` `panel` `panel-raised` `border` | 背景 / 卡片 / 浮起面 / 细边框 |
| 文本 | `text` `text-dim` | 正文 / 次要文本；正文对比度 ≥ 4.5:1 |
| 语义 | `success` `warning` `danger` | 成功 / 警告 / 危险 |
| 导航 | `nav-active` | 导航选中底色 |
| 代码 | `code-bg` `code-fg` | 代码块与等宽文本 |
| 强调 | `accents[]` `accents-soft[]` | 强调色板与其柔光底色（5 色） |
| 图标 | `icon` `icon-active` | 线性图标色 / 激活色（可选；缺省 `icon`=`text-dim`，`icon-active`=当前强调色） |
| 几何 | `radius` `radius-lg` `radius-card` | 8 / 12 / 16 px |

强调色索引持久化在 `settings.toml` 的 `accent_index`，越界时钳制到色板范围。

### 2.3 主题包格式

主题包是**纯数据**：一个文件夹含 `theme.toml`，不含任何可执行内容。安装位置
`~/.agent-harness-desktop/themes/<id>/theme.toml`。

```toml
id = "plum"                # 目录名：ascii 字母/数字/-/_，≤64，禁止 . 与 ..
name = "藕紫"
author = "agent-harness"
description = "柔和浅色的默认主题"

[colors.light]
background = "#f4f3f6"
panel = "#ffffff"
panel_raised = "#f7f6f9"
border = "#e6e4ea"
text = "#26242a"
text_dim = "#86838f"
success = "#3d7a4e"
warning = "#8f6614"
danger = "#a33a30"
nav_active = "#efe9f1"
code_bg = "#f6f4f8"
code_fg = "#3a373f"

[colors.dark]              # 同样的 12 个键

[[accents]]
name = "藕紫"
light = "#6f5d78"
light_soft = "#ede6ef"
dark = "#b9a6c4"
dark_soft = "#3a3440"

[radius]
base = 8
lg = 12
card = 16

# 可选：图标令牌（缺省时 icon 取 text_dim、icon_active 取当前强调色，
# 旧主题包不写这两项仍可加载）
# icon = "#86838f"
# icon_active = "#6f5d78"

[fonts]                    # 可选；空字符串表示沿用平台默认
title = "Songti SC, STSong, PingFang SC, serif"
mono = "Menlo, SF Mono, monospace"
```

校验规则（`ah_domain::validate_theme`）：

1. `id` 合法（见上）、`name` 非空；
2. 两种模式的 12 个颜色键均为 `#rgb` / `#rrggbb` / `#rrggbbaa`；`icon` / `icon_active` 可选，写了就必须是合法颜色；
3. 至少一个强调色，每个强调色的 4 个字段均为合法颜色；
4. 圆角 0..=48 px 且满足 `base <= lg <= card`；
5. 字体族不能换行。

内置包 `plum`（藕紫）与 `ink`（墨金）随应用发布，首次启动写入磁盘便于用户复制修改；
内置 id 为保留值：不可删除、不可被导入覆盖。删除当前使用中的主题包时自动回退到内置包。

### 2.4 安装流程

1. 设置 → 主题 → "导入主题文件夹…"，选择含 `theme.toml` 的目录；
2. 解析 → 校验 → 原子写入（临时文件 + fsync + rename，保留 `.bak`）；
3. 导入即激活，界面立即重绘；失败时状态行显示具体原因（解析错误 / 校验失败 / 保留 id）。

### 2.5 字体回退

`fonts.title` / `fonts.mono` 允许逗号分隔的族名列表；Slint 按顺序取第一个可用字体。
平台默认值由组装根（`main.rs`/`wiring.rs`）给出，主题包留空即沿用默认，避免某个发行版缺字体导致方框。

---

## 3. 桌宠资源包

桌宠包同样是**纯数据**：一个文件夹含 `pet.toml` 与精灵表 `sheet.png`，**不允许**任何脚本、二进制或可执行文件。
安装位置 `~/.agent-harness-desktop/pets/<id>/`。

```toml
id = "dafish"              # 目录名规则同主题包
name = "大肥鱼"
author = "navysummer"
description = "空闲时摇尾巴"
sheet = "sheet.png"        # 纯文件名，禁止 ../ 与路径分隔符
frame_width = 64
frame_height = 64

[window]
width = 128
height = 128
always_on_top = true
speech_bubble = true

[states.idle]
row = 0                    # 精灵表中的行
frames = 4                 # 该行动画帧数
fps = 6
loop = true

[states.thinking]
row = 1
frames = 2
fps = 8
loop = true
```

允许的状态键：`idle` / `thinking` / `working` / `waiting` / `done` / `error`，全部可选。

校验规则（`ah_domain::validate_manifest` + `validate_sheet`）：

1. `id` 合法、`name` 非空、`sheet` 是包内 `.png` 文件名；
2. 帧尺寸 1..=1024 px，窗口尺寸为正；
3. 至少一个状态；状态键必须在允许集合内；每状态 1..=64 帧、fps 1..=60；
4. 精灵表必须是可读 PNG（校验 IHDR，不解码像素），宽高为帧尺寸的整数倍，
   行数 ≥ 最大 `row + 1`，列数 ≥ 最大 `frames`。

安装流程：设置 → 桌宠 → "导入文件夹…" → 校验清单与精灵表 → 原子复制图片与规范化清单 →
立即生效。包内可选 `preview.png` 作为列表预览图，缺省时用精灵表本身。
删除当前使用中的桌宠包时清空选择，不会留下悬空引用。

桌宠窗口（`ui/pet-window.slint`）：普通浮动窗口（可拖动、可关闭），按当前状态选择动画行，
帧由精灵表裁剪播放（`source-clip-x/y/width/height`），气泡显示本地化的状态文案；
会话运行时切换到 `working`，空闲回到 `idle`。关闭窗口会把设置页的"显示桌宠"开关置为关并隐藏窗口
（不取消已选资源包），下次启动不再自动弹出；重新打开开关即再次显示。
窗口在 macOS 上为浮动层级（始终在普通窗口之上），其它平台为普通窗口。
窗口位置在拖动时持久化到 `settings.toml` 的 `pet_position`（`"x,y"` 物理像素，写入节流 400ms），
下次显示时恢复；为空则由窗口管理器决定位置。

---

## 4. 变更检查清单

- [ ] 新颜色/圆角/字号是否来自 `Theme.*` 令牌（否则违反 ADR-0007）；
- [ ] 新文案是否同时补齐中英两套 `UiTexts` 并在 `apply_texts` 注册；
- [ ] 阻塞操作是否移出 UI 线程；
- [ ] 新增配置是否走原子写 + `.bak`，密钥是否只进钥匙串；
- [ ] 平台矩阵（§0.3）是否仍可 `cargo check`。
