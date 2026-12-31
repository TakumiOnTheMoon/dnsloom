# DnsLoom

A cross-platform upstream DNS router & anti-leak desktop studio for Surge, Clash/Mihomo, and soft routers.

DnsLoom 将 **本地/运营商 DNS（`local_isp`）**、**国内 DoH（`domestic_doh`）** 与 **跨境加密 DoH/DoT（`overseas_doh`，可绑定本地代理端口）** 分池管理，通过严格的防抢答与分流策略消除 DNS 泄漏，并一键导出各客户端对接配置。

- 桌面壳与后端：**Tauri v2 + Rust**（零外部运行时依赖）
- DNS 路由引擎：原生 **MosDNS** 二进制作为 Sidecar，默认监听 `127.0.0.1:5353`（UDP/TCP），**绝不占用系统 53 端口**
- 前端：**Vue 3 + TypeScript + Vite**，CSS Design-Token 架构（组件内不硬编码 `#hex`）

> 规范化文档见 [`docs/00_PROJECT_INIT.md`](docs/00_PROJECT_INIT.md)。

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
│   ├── api/tauri.ts         # invoke() 命令封装
│   ├── types/dns.ts         # 上游池与路由规则类型
│   ├── components/StatusCard.vue
│   ├── App.vue
│   └── main.ts
├── src-tauri/               # Tauri v2 Rust 后端
│   ├── capabilities/default.json
│   ├── binaries/            # MosDNS sidecar（.gitignore）
│   ├── icons/
│   ├── src/{main,lib,config,models}.rs
│   ├── src/commands/{mod,health}.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── scripts/
│   ├── fetch_mosdns.ps1 / .sh
│   ├── New-DnsloomIcons.ps1
│   └── New-DnsloomDevCert.ps1
├── docs/00_PROJECT_INIT.md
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

## 环境要求

- Node.js ≥ 20、npm ≥ 10
- Rust stable ≥ 1.94（`tauri-plugin-shell` 2.6 要求；仅前端开发可不装）
- macOS 需 Xcode Command Line Tools；Windows 需 WebView2 Runtime（Win11 自带）


