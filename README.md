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
- **M2 进行中**：对话工作区第一刀已合入——会话启动/中断、流式渲染（文本增量/思考/工具卡片）、可测试视图模型；会话列表与恢复、模型选择待做。
