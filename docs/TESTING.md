# TESTING.md — DnsLoom 测试策略与验收金字塔

## 1. 测试分层

| 层级 | 执行方式 | 覆盖范围 | 触发时机 |
|---|---|---|---|
| **L1 静态与契约层** | `npm run typecheck`、`npm run build`、硬编码色值扫描、`generate_handler!` ↔ `invoke` 对齐核对 | TS 类型安全、打包产物、Design-Token 纪律、IPC 契约一致性 | 每次修改后必跑 |
| **L2 核心脚本断言层** | `scripts/verify-mosdns-yaml.ps1`、`scripts/verify-export-templates.ps1`、`scripts/verify-probe-logic.ps1` | 生成的 YAML 结构合法性、Surge/Clash/OpenWrt 模板字段、UDP 探针报文与 RCODE 解析 | 修改生成器/导出器/探针后必跑 |
| **L3 编译与静态分析层** | `cd src-tauri && cargo check --all-targets` + `cargo clippy` | Rust 语法、借用检查、跨平台类型与依赖 | 有 Rust 环境或 GitHub Actions CI |
| **L4 真实二进制集成层** | 启动 `mosdns start -c` + 发送真实 UDP/TCP 查询（A / AAAA / TYPE65） | 插件名合法性、`goto` 终止语义、代理字段 `socks5`、端口冲突识别 | 变更 MosDNS 版本或分流序列时 |
| **L5 桌面端冒烟层（发布前）** | 安装 `.dmg` / `.msi`，手工验证 5 项核心路径 | 首次启动、启停重启、系统托盘隐藏与退出无僵尸进程、Surge 接入实测、防泄漏自检全绿 | 每次打 `v*` Tag 发布前 |

## 2. 发布前冒烟验收清单（Release Smoke Checklist）

- [ ] macOS `.dmg` 与 Windows `.msi/.exe` 安装后可正常启动，默认端口为 `127.0.0.1:5335`。
- [ ] 点击"启动服务"后 3 秒内变为"运行中"，`run_dns_self_test` 4 项探针符合预期。
- [ ] 导出 Surge `.sgmodule` 接入后，国内直连与海外代理域名解析均正常，Fake-IP 未被破坏。
- [ ] 关闭主窗口后进程仍常驻系统托盘，DNS 服务不断流。
- [ ] 从托盘点击"退出 DnsLoom"后，任务管理器/活动监视器中无残留 `mosdns` 进程。
