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
本项目不重写 agent loop（与 pi-harness 的"Pi 拥有执行"一致）；每个内核一个适配器 crate，统一事件模型只覆盖各家交集，差集能力在对应内核启用时才暴露。

### ADR-0003 供应商切换 = 原子写入内核原生配置文件
参考 cc-switch：配置以"每内核一份供应商列表 + 一键启用"组织；密钥进系统钥匙串，JSON 只存 keyring 引用；写入只动关键字段并保留备份。

### ADR-0004 Git 通过 git CLI 子进程集成，不引入 git2
libgit2 的 C 依赖会显著恶化 arm32 交叉编译；git CLI 在所有目标平台可用。

### ADR-0005 运行历史以 JSONL 文件存储，暂不引入 SQLite
追加写零依赖、可 diff、可直接作 Trace 回放源；待 P2 出现查询/对比需求再评估。
