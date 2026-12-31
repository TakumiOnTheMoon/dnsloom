# DnsLoom

A cross-platform upstream DNS router & anti-leak desktop studio for Surge, Clash/Mihomo, and soft routers.

DnsLoom 将 **本地/运营商 DNS（`local_isp`）**、**国内 DoH（`domestic_doh`）** 与 **跨境加密 DoH/DoT（`overseas_doh`，可绑定本地代理端口）** 分池管理，通过严格的防抢答与分流策略消除 DNS 泄漏，并一键导出各客户端对接配置。

- 桌面壳与后端：**Tauri v2 + Rust**（零外部运行时依赖）
- DNS 路由引擎：原生 **MosDNS** 二进制作为 Sidecar，默认监听 `127.0.0.1:5335`（UDP/TCP），**绝不占用系统 53 端口**
- 前端：**Vue 3 + TypeScript + Vite**，CSS Design-Token 架构（组件内不硬编码 `#hex`），**Apple Liquid Glass** 玻璃材质视觉体系
- 常驻能力：**开机自启**（`tauri-plugin-autostart`，静默驻留托盘）+ **启动即拉起 DNS 服务**（`auto_start_dns`）+ **配置 JSON 备份/导入**（跨 Mac / Windows 迁移）
- 分流增强：**GeoSite 规则集**（`geosite_cn.txt` / `geosite_proxy.txt`，一键下载 + 镜像回退 + 原子写入，缺失时优雅回退到手动域名列表）

> 规范化文档见 [`docs/00_PROJECT_INIT.md`](docs/00_PROJECT_INIT.md)；工程治理与设计文档见文末「工程文档导航」。

## 快速开始

```bash
npm install
npm run dev            # 仅前端（浏览器预览）
npm run tauri dev      # 桌面应用（需 Rust 工具链）
npm run typecheck      # 类型检查
npm run build          # 前端构建
```

拉取 MosDNS sidecar 二进制（不入库）：

```bash
# Windows（x64）
pwsh -NoProfile -File scripts/fetch_mosdns.ps1
pwsh -NoProfile -File scripts/fetch_mosdns.ps1 -Proxy http://127.0.0.1:1080   # 走本地代理

# macOS（arm64 / amd64）
bash scripts/fetch_mosdns.sh
```

生成应用图标（Tauri 构建前必需）：

```powershell
pwsh -NoProfile -File scripts/New-DnsloomIcons.ps1
```

## 目录结构

```text
dnsloom/
├── src/                     # Vue 3 + TS 前端
│   ├── styles/tokens.css    # Design Tokens（唯一颜色/圆角/间距来源，含亮/暗主题）
│   ├── api/tauri.ts         # invoke() 命令封装（16 个命令）
│   ├── types/dns.ts         # 上游池 / 路由规则 / 服务状态 / 导出 / 探针类型
│   ├── components/          # StatusCard / PoolEditor / AntiLeakPanel / YamlPreviewModal
│   │                        # ExportPanel / LogViewer / SelfTestPanel
│   ├── App.vue              # 顶部状态栏 + 5 Tab（总览/上游池/防泄漏策略/配置导出/日志与自检）
│   └── main.ts
├── src-tauri/               # Tauri v2 Rust 后端
│   ├── capabilities/default.json
│   ├── binaries/            # MosDNS sidecar（.gitignore，仅保留 .gitkeep）
│   ├── icons/
│   ├── src/{main,lib,config,models}.rs
│   ├── src/commands/{mod,health,config,service,export,logs,probe,system}.rs
│   ├── src/core/{mod,mosdns_gen,supervisor,exporters,probe}.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── scripts/
│   ├── fetch_mosdns.ps1 / .sh          # 拉取 MosDNS sidecar
│   ├── New-DnsloomIcons.ps1            # 生成应用图标
│   ├── New-DnsloomDevCert.ps1          # 本地自签 TLS 证书
│   └── verify-*.ps1 / verify-workflows.cjs   # 结构 / 模板 / 探针 / 工作流校验
├── .github/workflows/{ci.yml,release.yml}
├── docs/                    # 见「工程文档导航」
├── AGENT.md                 # AI Agent 协作铁律
├── CHANGELOG.md
├── Caddyfile
├── index.html
├── package.json
├── tsconfig.json
├── vite.config.ts
└── README.md
```

## 本地开发 TLS 证书

本工程的本地 HTTPS 调试凭据由脚本在**本机**生成，不入库（`certs/` 已在 `.gitignore` 中忽略）。

```powershell
# 生成 certs/dnsloom-localhost.crt / .key / info.json（默认含 dnsloom.local、127.0.0.1 与 <user>.github.io）
pwsh -NoProfile -File scripts/New-DnsloomDevCert.ps1 -GithubUser TakumiOnTheMoon

# 自定义域名 / IP / 口令
pwsh -NoProfile -File scripts/New-DnsloomDevCert.ps1 -Domains dnsloom.local,dev.dnsloom.local -IpAddresses 127.0.0.1,::1 -Passphrase "your-pass"
```

生成的证书为 RSA-2048 自签 X.509 v3（SHA-256 签名、397 天），SAN 覆盖 `dnsloom.local`、`takumionthemoon.github.io`、`127.0.0.1`，扩展用途为 serverAuth + clientAuth；私钥为 PKCS#8 加密 PEM（AES-256-CBC，默认口令 `dnsloom-local`）。

配套的 `Caddyfile` 供本地带 HTTPS 的调试入口使用，证书路径即上述生成物（自行填入 `tls` 段）。

> 说明：GitHub Pages 的 TLS 由 GitHub 自动签发（`https://takumionthemoon.github.io/dnsloom/`），**不需要也不应该**上传自签证书；本目录只服务本地调试。

## 端口约定

| 端口 | 用途 | 约束 |
| --- | --- | --- |
| `5335` (UDP/TCP) | MosDNS 监听（**默认**） | 绝不占用 53；避开 5353 的 mDNS 占用 |
| `9091` | MosDNS 统计 / API | 本机回环 |
| `1420` | Vite dev server | `strictPort` |

## 核心流程（Phase 2 / 3）

1. 「上游池」页编辑 `local_isp` / `domestic_doh` / `overseas_doh` 三组池
2. 「防泄漏策略」页填境外代理隧道（如 `socks5://127.0.0.1:6153`）、开关 AAAA/TYPE65 过滤
3. 点「查看 YAML」实时预览生成的 `mosdns.yaml`（可一键复制）
4. 点「启动服务」→ Rust 写 `runtime/mosdns.yaml` → 拉起 mosdns sidecar → 3 秒就绪探测
5. 关闭窗口 = 隐藏到系统托盘，后台 DNS 服务继续运行；托盘菜单可启停/重启/退出
6. 「配置导出」页一键生成 Surge `.sgmodule` / Clash-Mihomo `dns:` / OpenWrt dnsmasq 片段（可复制或另存为文件）
7. 「日志与自检」页查看 `logs/mosdns.log`（级别筛选/搜索/自动刷新），并跑 4 项 DNS 防泄漏自检（连通性 / 国内直连池 / 跨境安全池 / 过滤策略）

自检与 YAML 结构校验脚本：

```powershell
pwsh -NoProfile -File scripts/verify-mosdns-yaml.ps1        # 生成结构用真实 mosdns 校验
pwsh -NoProfile -File scripts/verify-export-templates.ps1   # 导出模板关键行核对
pwsh -NoProfile -File scripts/verify-probe-logic.ps1        # 探针报文构造与应答解析
```

## 常驻与配置迁移（v0.2.0）

「总览」页的 **常驻与备份** 卡片提供：

| 能力 | 说明 |
| --- | --- |
| 开机自动启动 DnsLoom | 走 `tauri-plugin-autostart`（macOS 用 LaunchAgent），登录后以 `--silent` 静默驻留托盘 |
| 启动应用时自动拉起 DNS 服务 | 写入 `DnsConfig.auto_start_dns`，下次启动 DnsLoom 时自动 `supervisor.start()` |
| 导出配置备份 (JSON) | 导出 `dnsloom.config.v1` 包裹格式（含 `exported_at` / `app_version`），默认下载 `dnsloom-backup-YYYYMMDD.json` |
| 导入配置备份 (JSON) | 支持包裹格式或裸 `DnsConfig`；**导入前后端强制 `validate()`**，校验失败不覆盖现有配置 |

## GeoSite 规则集（v0.2.0）

「防泄漏策略」页的 **GeoSite 规则集** 卡片支持用全量规则替代手工域名列表：

| 能力 | 说明 |
| --- | --- |
| 规则集文件 | `runtime/rules/geosite_cn.txt`（国内直连）、`runtime/rules/geosite_proxy.txt`（海外代理） |
| 一键下载 / 更新 | 主源不可达时自动回退镜像（默认 `https://ghproxy.net/`，可在卡片内自定义前缀） |
| 安全写入 | 先写 `*.tmp`，校验有效条目数 ≥ 100 后再 `rename` 覆盖，避免下载中断损坏规则 |
| 分流顺序 | 海外代理集 → 国内直连集 → 手动 `domesticDomains` → 兜底跨境加密池 |
| 优雅降级 | 开关打开但规则文件缺失时，跳过 `domain_set` 插件并回退手动列表（MosDNS 不会因缺失文件启动失败） |

## 环境要求

- Node.js ≥ 20、npm ≥ 10
- Rust stable ≥ 1.94（`tauri-plugin-shell` 2.6 要求；仅前端开发可不装）
- macOS 需 Xcode Command Line Tools；Windows 需 WebView2 Runtime（Win11 自带）

## 工程文档导航

| 文档 | 职责 |
| --- | --- |
| [`AGENT.md`](AGENT.md) | AI Agent 协作铁律：架构边界、MosDNS v5 实测约束、IPC 契约同步规则、DoD 与安全铁律 |
| [`docs/PRODUCT_DESIGN.md`](docs/PRODUCT_DESIGN.md) | 产品设计：定位与非目标、5 Tab 信息架构、Design-Token 视觉与交互原则 |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | 研发设计：分层架构、配置/托管/查询三条数据流、16 个 IPC 命令清单、跨平台与安全边界 |
| [`docs/TESTING.md`](docs/TESTING.md) | 测试策略：L1~L5 验收金字塔、校验脚本清单、发布前冒烟清单 |
| [`docs/DOCS_AND_RELEASE_POLICY.md`](docs/DOCS_AND_RELEASE_POLICY.md) | 文档同步策略、SemVer 与三处版本号一致性、CHANGELOG 维护规则 |
| [`docs/00_PROJECT_INIT.md`](docs/00_PROJECT_INIT.md) | 项目初始化规范与 Phase 1~4 实现记录（含 MosDNS 实测结论、sha256 仓库 CI 坑） |
| [`CHANGELOG.md`](CHANGELOG.md) | 版本变更记录（Keep a Changelog 格式） |



