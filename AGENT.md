# AGENT.md — DnsLoom AI Agent 协作与工程约束总纲

> 所有在本仓库工作的 AI Agent（Cline / Roo Code / Codex / Gemini CLI 等）在修改任何代码前，必须完整阅读并遵守本文件。

## 1. 项目一句话定位

**DnsLoom**（`com.takumi.dnsloom`）是一款基于 **Tauri v2 (Rust) + Vue 3 (TypeScript) + MosDNS v5 Sidecar** 的跨平台（macOS + Windows）上层 DNS 路由与防泄漏桌面应用，专为 **Surge / Clash (Mihomo) / 软路由** 提供多池分流上游 DNS。

## 2. 核心架构边界（严禁突破）

1. **默认端口铁律**：默认监听 `127.0.0.1:5335`（UDP/TCP），内部 API `127.0.0.1:9091`。**严禁**将默认值改回 `53`（特权端口）或 `5353`（系统 mDNS 冲突端口）。
2. **禁止侵入系统网络**：严禁调用任何修改 macOS / Windows 系统 DNS、网卡、防火墙或系统代理设置的命令。
3. **禁止破坏 Fake-IP 链路**：DnsLoom 只作为 Surge / Clash 的上游 DNS，不接管局域网 `53` 端口；`export` 模板必须保留 `always-real-ip` / `fake-ip-filter` 等白名单。
4. **引擎解耦**：前端与业务逻辑只能读写 `src-tauri/src/models.rs` 中定义的引擎无关结构化 JSON 模型（`local_isp` / `domestic_doh` / `overseas_doh`），仅允许在 `src-tauri/src/core/mosdns_gen.rs` 中将其渲染为 MosDNS v5 YAML。
5. **跨平台路径**：Rust 端严禁硬编码 `/` 分隔符或平台专属绝对路径，统一使用 `std::path::PathBuf` 和 `app.path().app_data_dir()`。

## 3. MosDNS v5 实测约束（不可违反）

1. **`goto` 只能指向 `sequence` 插件**，不得直连 `forward` 或 `cache` 插件（必须包裹为 `forward_*_seq`）。
2. **`goto` 是"跳转并终止"语义**，命中即结束当前序列，禁止在其后添加多余的 `accept`。
3. **`forward` upstream 禁止写入 `dial_timeout` 键**；跨境代理字段 `socks5` 必须为 `host:port` 格式（不带 `socks5://` 前缀）。

## 4. 前后端 IPC 契约同步规则

任何在 `src-tauri/src/lib.rs` 的 `generate_handler!` 中新增、删除或改名的命令，**必须在同一提交中**同步更新：

- `src/types/dns.ts`（Rust `snake_case` 与 TS 字段对齐）
- `src/api/tauri.ts`（`invoke` 名称与 camelCase 参数映射对齐）
- `docs/ARCHITECTURE.md` 中的 IPC 命令清单表

## 5. 前端 UI 约束

- 所有颜色、圆角、阴影、间距必须引用 `src/styles/tokens.css` 中的 CSS 变量。
- **严禁**在任何 `.vue` / `.ts` / `.css`（`tokens.css` 除外）中出现硬编码的 `#hex`、`rgb()`、`hsl()` 色值。
- 新增表单或开关必须同时提供亮色/暗色主题验证。

## 6. 任务完成定义（Definition of Done）

每次完成需求或修复后，必须按顺序执行并汇报以下结果：

1. 前端检查：`npm run typecheck && npm run build` 零错误。
2. 色值检查：确认除 `src/styles/tokens.css` 外无新增硬编码色值。
3. 脚本校验（如改动生成器/导出器/探针）：运行 `scripts/verify-*.ps1`（或对应跨平台脚本）确认通过。
4. Rust 检查：若环境有 `cargo`，运行 `cd src-tauri && cargo check --all-targets`；若无 `cargo`，明确标注"本机无 cargo，待 CI 复核"，并人工核对 `generate_handler!` 与 `src/api/tauri.ts` 一一对应。
5. 文档同步：对照 `docs/DOCS_AND_RELEASE_POLICY.md` 更新 `README.md` / `docs/` / `CHANGELOG.md`。

## 7. 安全与 Git 铁律

- 严禁提交任何私钥、明文 Token、`.env`、`src-tauri/binaries/mosdns*`、`runtime/`、`*.log`。
- 严禁在未经用户明确授权的情况下使用用户个人 SSH Key 强推或绕过 Deploy Key 限制。
- 涉及大范围重构前，先说明受影响文件清单与回滚点（Git commit/branch）。
