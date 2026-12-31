# Changelog

本文件记录 DnsLoom 的所有重要变更。
格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。

## [Unreleased]

_暂无。_

## [0.2.0] - 2026-12-31

v0.2.0：Apple Liquid Glass UI 设计系统、GeoSite 规则集与防泄漏分流、开机自启与配置备份，以及托盘体验打磨。

### Added

- **开机自启**：接入 `tauri-plugin-autostart`，新增 `get_autostart_enabled` / `set_autostart_enabled` 命令；
  自启时以 `--silent` 启动并静默隐藏主窗口、驻留系统托盘。
- **启动即拉起 DNS 服务**：`DnsConfig` 新增 `auto_start_dns`（`#[serde(default)]` 兼容旧配置），
  开启后应用启动会自动 `supervisor.start()`。
- **配置备份 / 迁移**：新增 `export_config_json` / `import_config_json`（`dnsloom.config.v1` 包裹格式，
  也兼容裸 `DnsConfig`）；导入前强制 `validate()`，校验失败不覆盖现有配置。
- 前端新增 `SettingsCard.vue`（「常驻与备份」卡片：两个胶囊开关 + 导出/导入 JSON），挂载在「总览」页。
- **Apple Liquid Glass 设计系统**：`tokens.css` 新增玻璃令牌（`--glass-*`、`--ambient-canvas`、`--radius-*`），
  新增 `src/styles/glass.css`（`.glass-panel` / `.glass-elevated` / `.glass-pill` / `.glass-button` / `.glass-input`），
  顶栏改为悬浮胶囊、Tab 改为胶囊导航；含 `@supports not (backdrop-filter)` 与
  `prefers-reduced-transparency` 降级、`prefers-reduced-motion` 关闭动效。
- **GeoSite 规则集**：新增 `core/ruleset.rs`（下载 / 校验 / 原子写入 / 统计 / 清理）与
  `commands/ruleset.rs`（`get_ruleset_status` / `update_rulesets` / `clear_rulesets`）；
  规则文件落盘到 `runtime/rules/geosite_cn.txt` 与 `geosite_proxy.txt`，支持镜像前缀与自动回退。
- `mosdns_gen.rs` 新增 `render_yaml_with_rules()`：按需生成 `domain_set` 插件并在
  `main_sequence` 中按「海外代理集 → 国内直连集 → 手动列表 → 兜底」分流；
  规则文件缺失时**优雅降级**（跳过 `domain_set` + YAML 顶部注释），不影响服务启动。
- `LeakProtection` 新增 `use_geosite_rules` / `ruleset_mirror`（均带 `#[serde(default)]`，旧配置与备份零报错）。
- 前端新增 `RulesetCard.vue`（玻璃态状态卡：开关、两个规则文件状态、镜像输入、一键更新 / 清空），挂载在「防泄漏策略」页。
- **托盘体验打磨**：左键点击托盘图标在「隐藏 ↔ 显示并聚焦」间切换；Tooltip 随服务状态动态同步
  （`DnsLoom — 运行中 (127.0.0.1:5335 | PID 12345)` / `已停止` / `启动中...` / `错误（请打开主窗口查看）`）；
  启停菜单项文案随状态在「启动服务 / 停止服务」间切换；退出前先 `supervisor.stop()` 再 `exit(0)`。

### Changed

- 中性表面令牌（`--dl-color-bg-elevated` / `--dl-color-bg-inset` / `--dl-color-border*`）改为半透明玻璃取值，
  亮/暗双主题同步；等宽内容区（日志 / YAML / 代码预览）使用更高不透明度的 `--glass-bg-code`。

## [0.1.0] - 2026-12-31

首个可运行版本：完成 Phase 1~4（骨架 → 核心引擎 → 导出/日志/自检 → CI/Release）。

### Added

- 工程治理基线：`AGENT.md`、`docs/PRODUCT_DESIGN.md`、`docs/ARCHITECTURE.md`、`docs/TESTING.md`、`docs/DOCS_AND_RELEASE_POLICY.md`。
- **Phase 1 骨架**：Tauri v2 + Vue 3 + Vite 工程结构；`src/styles/tokens.css` Design Tokens（亮/暗双主题）；
  `src/types/dns.ts` 与 `src-tauri/src/models.rs` 一一对应的引擎无关模型；`check_health` 环境探测命令。
- **Phase 2 核心引擎**：`core/mosdns_gen.rs` 三池防泄漏 YAML 生成器；`core/supervisor.rs` Sidecar 生命周期托管
  （启动/停止/重启、3 秒就绪探测、崩溃自愈 1s/3s/5s 最多 3 次、状态事件 `dnsloom://service-status`）；
  系统托盘（状态行 + 显示主窗口 + 启停 + 重启 + 退出，关闭窗口隐藏到托盘）。
- **Phase 3 可观测**：`core/exporters.rs` 一键导出 Surge `.sgmodule` / Clash-Mihomo `dns:` / OpenWrt `dnsmasq`；
  `core/probe.rs` 纯 Rust UDP 探针（A / AAAA / HTTPS=65）；`commands/logs.rs` 日志读取与清空；
  `commands/probe.rs` 4 项防泄漏自检；前端 `ExportPanel` / `LogViewer` / `SelfTestPanel`。
- **Phase 4 工程化**：`.github/workflows/ci.yml`（macOS + Windows 双端 `typecheck` / `build` / `cargo check` / `clippy`）；
  `.github/workflows/release.yml`（`v*` Tag → `.dmg` / `.msi` Draft Release）；
  `commands/system.rs` 的 `open_runtime_dir`（白名单 `logs` / `runtime`）；`bundle.macOS.minimumSystemVersion = 13.0`。
- 校验脚本：`scripts/verify-mosdns-yaml.ps1`、`scripts/verify-export-templates.ps1`、
  `scripts/verify-probe-logic.ps1`、`scripts/verify-workflows.cjs`。
- 本地调试脚本：`scripts/New-DnsloomDevCert.ps1`（自签 TLS 证书）、`scripts/New-DnsloomIcons.ps1`（应用图标）。

### Changed

- **BREAKING**：默认监听端口由 `127.0.0.1:5353` 迁移为 **`127.0.0.1:5335`**，避开 macOS `mDNSResponder`
  与 Windows `svchost` 对 UDP 5353 的占用；用户仍可在「防泄漏策略」页自定义端口。
- `LeakProtection` 模型扩展：`proxy_url`、`block_aaaa_for_overseas`、`block_https_record`、`domestic_domains`。
- CI 采用 `actions/checkout@v7` + `fetch-depth: 0`，以支持本仓库的 **sha256 object format**。

### Fixed

- `check_health` 端口占用归因：区分"系统 mDNS 占用"与"mosdns 正在监听"，避免把 mDNS 误判为服务就绪。
- MosDNS v5 生成器：`goto` 改为指向 `sequence` 包装插件（`forward_*_seq`），并去掉命中分支后多余的 `accept`。
- 跨境池 `socks5` 字段归一化为 `host:port`（去掉 `socks5://` 前缀）。
- `release.yml` 去除动态 job `name` / `shell` 表达式（改为静态 job 名 + 按平台拆 fetch step），修复 GitHub 无法解析该 workflow 导致发布无法出包的问题。

### Security

- 自签证书、私钥与 `src-tauri/binaries/mosdns*` 均通过 `.gitignore` 排除，不入库。
- `open_runtime_dir` 仅接受 `logs` / `runtime` 两个子目录白名单，防路径穿越。
- `export_client_config` 生成的 Surge 模板默认留空 `encrypted-dns-server`，避免客户端绕过 DnsLoom 直连加密 DNS。
