# DOCS_AND_RELEASE_POLICY.md — 文档同步更新与版本发布策略

## 1. `README.md` 强制同步规则

出现以下任一变更时，**必须在同一个 Commit/PR 中更新 `README.md`**：

- 新增/移除核心功能或修改 5 个主 Tab 结构；
- 变更默认端口（如 `5335` / `9091`）、配置路径或 Sidecar 拉取命令；
- 变更构建/开发环境要求（Node 版本、Rust 版本、依赖工具）；
- 变更客户端对接模板（Surge / Clash / OpenWrt）的接入方式。

## 2. `docs/` 维护矩阵

| 变更内容 | 必改文档 |
|---|---|
| 产品范围、Tab、交互原则、视觉规范 | `docs/PRODUCT_DESIGN.md` |
| 模块拆分、IPC 命令、数据流、安全策略、MosDNS 约束 | `docs/ARCHITECTURE.md` + `AGENT.md` |
| 测试脚本、CI 流水线、验收标准 | `docs/TESTING.md` |
| 面向用户的版本变更、破坏性改动 | `CHANGELOG.md` |

## 3. 版本号与发布规范（SemVer）

- 采用 `MAJOR.MINOR.PATCH`（如 `v0.1.0`），并确保以下三处版本一致：

  1. `package.json` → `version`
  2. `src-tauri/Cargo.toml` → `version`
  3. `src-tauri/tauri.conf.json` → `version`

- Commit Message 采用 Conventional Commits：`feat:` / `fix:` / `docs:` / `chore:` / `refactor:` / `test:` / `ci:`。
- 仅在 CI 双端通过后打 `v*` Tag 触发 Release Workflow 生成 Draft Release，完成 L5 冒烟后再转为正式发布。

## 4. `CHANGELOG.md` 维护规则

在根目录维护 `CHANGELOG.md`，按 `[Unreleased]` → `[x.y.z]` 分节，每节使用
`Added / Changed / Fixed / Security` 四个小节。

- 每次发版前，把 `[Unreleased]` 的内容整理到新版本号小节，并刷新顶部链接。
- 破坏性变更必须在 `Changed` 里以 **BREAKING** 开头显式标注。
- 版本号小节与 Git Tag 一一对应（`v0.1.0` ↔ `## [0.1.0]`）。
