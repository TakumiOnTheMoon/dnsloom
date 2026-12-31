# 00_PROJECT_INIT.md — DnsLoom 项目初始化规范（定稿）

## 1. 项目定位
**DnsLoom**（`com.takumi.dnsloom`）是一款跨平台（macOS + Windows）的上层 DNS 路由与防泄漏桌面应用，专为配合 **Surge / Clash (Mihomo) / 软路由** 使用而设计：
- **核心价值**：将 **本地/运营商 DNS（`local_isp`）**、**国内 DoH（`domestic_doh`）** 与 **跨境加密 DoH/DoT（`overseas_doh`，支持绑定本地代理端口）** 分池管理，通过严格的防抢答与分流策略消除 DNS 泄漏，并一键导出各客户端对接配置。
- **桌面壳与后端**：`Tauri v2` + `Rust`（零外部运行时依赖），负责结构化配置读写、生成 `MosDNS` YAML 配置、托管 `MosDNS` Sidecar 生命周期、导出 Surge/Clash/软路由对接片段。
- **DNS 路由引擎**：托管原生 `MosDNS` 二进制作为 Sidecar，默认监听 `127.0.0.1:5353`（UDP/TCP），**绝不占用系统 53 端口**，不破坏 Surge Fake-IP 与代理分流。
- **前端界面**：`Vue 3 + TypeScript + Vite`，严格遵循 **CSS Design-Token 架构**（禁止在组件中硬编码 `#hex` 颜色值）。

## 2. 目录结构规范
```text
dnsloom/
├── src/                         # Vue 3 + TypeScript 前端
│   ├── styles/
│   │   └── tokens.css           # Design Tokens（唯一颜色/圆角/间距来源，含亮/暗主题）
│   ├── api/
│   │   └── tauri.ts             # Tauri invoke() 命令封装
│   ├── types/
│   │   └── dns.ts               # 上游池与路由规则 TypeScript 类型定义
│   ├── components/
│   │   └── StatusCard.vue       # 状态卡片组件
│   ├── App.vue
│   └── main.ts
├── src-tauri/                   # Tauri v2 Rust 后端
│   ├── capabilities/
│   │   └── default.json         # Tauri v2 权限声明（含 shell/tray/fs）
│   ├── binaries/                # 存放跨平台 MosDNS Sidecar 二进制（加入 .gitignore）
│   │   └── .gitkeep
│   ├── icons/                   # 应用图标占位
│   ├── src/
│   │   ├── main.rs              # 入口（仅调用 lib::run）
│   │   ├── lib.rs               # Tauri Builder、状态注册、命令挂载
│   │   ├── config.rs            # 跨平台路径与默认端口常量（5353 / 9091）
│   │   ├── models.rs            # 引擎无关的 DnsConfig / UpstreamPool 结构化模型
│   │   └── commands/
│   │       ├── mod.rs
│   │       └── health.rs        # Phase 1 环境探测与 Sidecar 就绪检查
│   ├── Cargo.toml
│   └── tauri.conf.json
├── scripts/
│   ├── fetch_mosdns.sh          # macOS (arm64/amd64) 拉取 MosDNS 到 src-tauri/binaries/
│   └── fetch_mosdns.ps1         # Windows (x64) 拉取 MosDNS 到 src-tauri/binaries/
├── docs/
│   └── 00_PROJECT_INIT.md
├── index.html
├── package.json
├── tsconfig.json
├── vite.config.ts
├── .gitignore
└── README.md
```

## 3. 实现状态（Phase 1 已完成）

| 模块 | 文件 | 状态 |
| --- | --- | --- |
| 前端入口 | `src/main.ts`, `src/App.vue` | ✅ |
| Design Tokens | `src/styles/tokens.css` | ✅ 亮/暗两套，组件零硬编码色值 |
| 类型定义 | `src/types/dns.ts` | ✅ 与 `models.rs` 对齐（snake_case） |
| 命令封装 | `src/api/tauri.ts` | ✅ `checkHealth` / `loadDnsConfig` / `saveDnsConfig` |
| 状态卡片 | `src/components/StatusCard.vue` | ✅ 支持 neutral/success/warning/danger/info |
| Rust 入口 | `src-tauri/src/main.rs` | ✅ 仅调用 `lib::run` |
| Rust 装配 | `src-tauri/src/lib.rs` | ✅ 注册 `AppPaths` 状态 + 3 个命令 |
| 常量/路径 | `src-tauri/src/config.rs` | ✅ `LISTEN_ADDR=127.0.0.1:5353`，`API_PORT=9091` |
| 数据模型 | `src-tauri/src/models.rs` | ✅ 三池 + 规则 + 防泄漏策略，含默认配置 |
| 健康检查 | `src-tauri/src/commands/health.rs` | ✅ 环境探测 / sidecar 版本 / 端口占用 / **端口归属判定**（区分 mDNS 与 mosdns） |
| 权限声明 | `src-tauri/capabilities/default.json` | ✅ core + shell sidecar |
| 图标 | `src-tauri/icons/*.png|ico` | ✅ 由 `scripts/New-DnsloomIcons.ps1` 生成 |
| Sidecar 拉取 | `scripts/fetch_mosdns.{ps1,sh}` | ✅ 指向 v5.3.4 真实资产名 |
| 本地 HTTPS 调试 | `scripts/New-DnsloomDevCert.ps1`, `Caddyfile` | ✅ 见 README |

### 3.1 命令约定

| 命令 | 入参 | 返回 |
| --- | --- | --- |
| `check_health` | — | `HealthReport`（camelCase） |
| `load_dns_config` | — | `DnsConfig`（文件不存在时返回默认三池配置） |
| `save_dns_config` | `config: DnsConfig` | `void` |

### 3.2 端口约定

| 端口 | 用途 | 约束 |
| --- | --- | --- |
| `5353` (UDP/TCP) | MosDNS 监听 | **绝不占用 53**，避免破坏 Surge Fake-IP |
| `9091` | MosDNS 统计/API | 本机回环 |
| `1420` | Vite dev server | `strictPort`，Tauri 固定 |

> ⚠️ Windows 上 **UDP 5353 默认被 mDNS 服务（svchost / Dnscache）占用**，绑定时会报
> `bind: An attempt was made to access a socket in a way forbidden by its access permissions`。
> 本项目的 `check_health` 会探测该端口并在 `issues` 中提示，界面侧据此显示「端口已被占用」。
> 解决方式（任选其一）：停用/关闭系统的 mDNS 响应器，或在配置里改用其它本地端口。

### 3.3 MosDNS 5.x 关键事实（已实测）

| 项目 | 结论 |
| --- | --- |
| 版本命令 | `mosdns version`（**不是** `-v` / `--version`），输出形如 `v5.3.4-0-gb732318` |
| 启动 | `mosdns start -c <config.yaml> [-d <workdir>]` |
| 配置生成 | `mosdns config gen <file>` 可产出官方模板 |
| 最小配置 | `forward`（args.upstreams[].addr）+ `udp_server`/`tcp_server`（args.entry 指向 forward 的 tag、args.listen） |
| 上游地址 | DoH 写 `https://1.1.1.1/dns-query`；plain DNS 写 `223.5.5.5:53` |
| 实测 | 以 `223.5.5.5:53` 为上游拉起 sidecar 后，UDP 查询 `example.com` 可拿到 2 条 A 记录 ✅ |

### 3.4 拉取 sidecar 的网络注意

GitHub Release 的资产真实域名是 `objects.githubusercontent.com`，境内直连/部分代理会超时。
`scripts/fetch_mosdns.ps1` 因此内置**镜像回退**：先试官方地址，失败再试 `https://ghproxy.net/<原地址>`，
并优先使用系统 `curl.exe`（对 SOCKS 代理与断点重试更友好）。`-Proxy` 参数传一个 `host:port` 即可
（脚本会自动改用 `socks5h://`）：

## 4. 开发命令

```bash
npm install                 # 安装前端依赖
npm run dev                 # 仅前端（浏览器预览，health 命令会给出提示）
npm run tauri dev           # 启动桌面应用（需先安装 Rust 工具链）
npm run tauri build         # 打包（需先跑 fetch_mosdns 拉取 sidecar）

pwsh -NoProfile -File scripts/fetch_mosdns.ps1 -Proxy http://127.0.0.1:1080  # Windows 拉 sidecar
bash scripts/fetch_mosdns.sh                                                 # macOS 拉 sidecar
```

## 5. Phase 2 已完成（核心引擎 / Sidecar 托管 / 托盘）

| 模块 | 文件 | 说明 |
| --- | --- | --- |
| YAML 生成器 | `src-tauri/src/core/mosdns_gen.rs` | 三池严格隔离 + 跨境池 socks5 隧道 + 防抢答序列 |
| Sidecar 托管 | `src-tauri/src/core/supervisor.rs` | start/stop/restart、3 秒就绪探测、崩溃自拉起（1s/3s/5s，最多 3 次） |
| 配置命令 | `src-tauri/src/commands/config.rs` | `preview_mosdns_yaml` / `validate_dns_config` / `save_dns_config_and_sync` |
| 服务命令 | `src-tauri/src/commands/service.rs` | `start_dns` / `stop_dns` / `restart_dns` / `get_service_status` |
| 系统托盘 | `src-tauri/src/lib.rs` | 状态行 + 显示主窗口 + 启停 + 重启 + 退出；关闭窗口→隐藏到托盘 |
| 前端三池 UI | `src/components/PoolEditor.vue` | 三组池（local_isp / domestic_doh / overseas_doh）增删改 |
| 防泄漏面板 | `src/components/AntiLeakPanel.vue` | 代理隧道、类型过滤、监听端口/API 端口 |
| YAML 预览 | `src/components/YamlPreviewModal.vue` | 实时预览 + 一键复制 |
| 主界面 | `src/App.vue` | 顶部服务状态栏 + Tab（总览 / 上游池 / 防泄漏策略） |

### 5.1 默认端口迁移（5353 → 5335）

| 常量 | 值 |
| --- | --- |
| `LISTEN_HOST` | `127.0.0.1` |
| `LISTEN_PORT` | **`5335`**（避开 macOS `mDNSResponder` / Windows `svchost` 的 UDP 5353） |
| `LISTEN_ADDR` | `127.0.0.1:5335` |
| `API_PORT` | `9091` |

用户若把监听改回 `5353`，`check_health` 会给出「检测到系统 mDNS 占用…建议改用 5335」的提示。

### 5.2 MosDNS v5.3.4 实测确认的 YAML 语法（关键！）

| 语法 | 结论 |
| --- | --- |
| `exec: $tag` | ✅ 调用可执行插件（forward / cache） |
| `exec: goto seq_tag` | ✅ 但**只能跳到 sequence 类型插件**（跳到 forward/cache 会报 `can not find goto target`） |
| `matches: "qname suffix cn"` | ✅ 条件匹配；支持 `qname full`、`qname keyword`、`qtype 28 / 65` |
| `exec: reject` | ✅ 拒绝查询（`reject 3` 也可） |
| forward upstream `socks5: "host:port"` | ✅ 写成 `host:port`（不要带 `socks5://` 前缀） |
| forward upstream `dial_timeout` | ❌ 不是合法键（会报 `has invalid keys`） |
| `api.http` | ✅ `127.0.0.1:<port>` |

因此生成器里：三个 forward 各自包一层 `forward_*_seq` 子序列，主序列用 `goto` 跳到它们。

校验脚本：`pwsh -NoProfile -File scripts/verify-mosdns-yaml.ps1`（用真实 mosdns 二进制校验生成结构）。

### 5.3 运行期路径

| 用途 | 路径 |
| --- | --- |
| 结构化配置 | `<app_config_dir>/dnsloom.config.json` |
| 生成的 YAML | `<app_config_dir>/runtime/mosdns.yaml` |
| mosdns 日志 | `<app_data_dir>/logs/mosdns.log` |

（Windows 上 `app_config_dir` ≈ `%APPDATA%\com.takumi.dnsloom`；macOS 上 ≈ `~/Library/Application Support/com.takumi.dnsloom`）

### 5.4 崩溃自拉起策略

`watch()` 每秒 `try_wait()` 检测子进程；非主动停止的异常退出按 **1s → 3s → 5s** 退避重启，连续 3 次失败后置 `error` 并停止重试。`stop()` 会先置 `stopping = true`，因此主动停止不会触发重启。

## 6. Phase 3 已完成（配置导出 / 实时日志 / 防泄漏自检）

| 模块 | 文件 | 说明 |
| --- | --- | --- |
| 客户端导出 | `src-tauri/src/core/exporters.rs` | Surge `.sgmodule` / Clash-Mihomo `dns:` 片段 / OpenWrt dnsmasq 片段 |
| DNS 探针 | `src-tauri/src/core/probe.rs` | 纯 Rust UDP 探针（A / AAAA / HTTPS=65），2.5s 超时，解析 RCODE / ANCOUNT / 延迟 |
| 导出命令 | `src-tauri/src/commands/export.rs` | `export_client_config` / `save_export_file` |
| 日志命令 | `src-tauri/src/commands/logs.rs` | `read_mosdns_logs(limit, levelFilter, keyword)` / `clear_mosdns_logs` |
| 自检命令 | `src-tauri/src/commands/probe.rs` | `run_dns_self_test(options?)` → 4 项探针 + 修复建议 |
| 导出面板 | `src/components/ExportPanel.vue` | 目标切换 + 一键复制（已复制反馈）+ 导出到文件 |
| 日志面板 | `src/components/LogViewer.vue` | 级别筛选 / 关键字 / 自动刷新 / 自动滚动 / 清空 |
| 自检面板 | `src/components/SelfTestPanel.vue` | 4 项探针卡片、耗时、记录详情、修复建议 |
| 主界面 | `src/App.vue` | 5 个 Tab：总览 / 上游池 / 防泄漏策略 / 配置导出 / 日志与自检 |

### 6.1 导出的三份模板要点

| 目标 | 关键内容 |
| --- | --- |
| Surge | `#!name/#!desc`、`[General]`、`dns-server = <host>:<port>`、`encrypted-dns-server =`（留空）、`always-real-ip` 白名单 |
| Clash / Mihomo | `dns:` + `enable: true` + `enhanced-mode: fake-ip` + `default-nameserver` / `nameserver` 指向 `<host>:<port>` + `fallback: []` + `fake-ip-filter` |
| OpenWrt | 监听为回环时给出警告；`no-resolv` + `server=<host>#<port>`；附 uci 命令 |

> 已实测核对：三份模板的关键行与规格 3.1/3.2/3.3 一致（`scripts/verify-export-templates.ps1`）。

### 6.2 自检探针（4 项）

| # | 名称 | 查询 | 预期 |
| --- | --- | --- | --- |
| 1 | 服务连通性 | `example.com` (A) | RCODE=NOERROR 且 ANCOUNT≥1 |
| 2 | 国内直连池 | `www.baidu.com` (A) | RCODE=NOERROR（记录延迟） |
| 3 | 跨境安全池 | `www.google.com` (A) | RCODE=NOERROR 且 ANCOUNT≥1（失败提示检查 `proxy_url`） |
| 4 | 记录过滤策略 | `www.apple.com` (HTTPS/AAAA) | 若开启屏蔽 → ANCOUNT=0 |

实测验算（用等价报文向真实 mosdns 查询）：A→rcode 0 / ancount 2；`qtype 28 → reject` 时 AAAA→rcode 5 / ancount 0；HTTPS(65) 正常返回 3 条（327 字节）。

### 6.3 命令清单（Phase 3 新增 5 个，共 15 个）

新增：`export_client_config`、`save_export_file`、`read_mosdns_logs`、`clear_mosdns_logs`、`run_dns_self_test`。
前后端 15 个命令名称已逐一核对一致。

## 7. Phase 4 已完成（CI / Release / 目录打开 / Git 推送）

| 模块 | 文件 | 说明 |
| --- | --- | --- |
| CI | `.github/workflows/ci.yml` | push(main) / PR / 手动：macOS + Windows 双端 `npm ci + typecheck + build`，拉取 mosdns，`cargo check --all-targets`，clippy 仅报告 |
| Release | `.github/workflows/release.yml` | `v*` tag 触发：`tauri-apps/tauri-action@v0` 构建 `.dmg` / `.msi` 并创建 Draft Release |
| 打开目录 | `src-tauri/src/commands/system.rs` | `open_runtime_dir(subdir?)`：白名单 `logs` / `runtime`，macOS `open` / Windows `explorer` / Linux `xdg-open` |
| 前端 | `src/App.vue` + `src/api/tauri.ts` | 总览页「打开数据目录 / 日志目录 / 运行目录」按钮 + `openRuntimeDir()` 封装 |
| 打包字段 | `src-tauri/tauri.conf.json` | 补 `bundle.macOS.minimumSystemVersion = "13.0"`；`externalBin` 保持 `binaries/mosdns`（无 triple 后缀） |
| 托盘状态行 | `src-tauri/src/lib.rs` + `core/supervisor.rs` | 状态变化时同步刷新托盘「状态：运行中 (host:port)」/「已停止」 |

### 7.1 ⚠️ sha256 仓库的 CI 关键坑（已实测踩过）

本仓库使用 **sha256 object format**（`extensions.objectformat=sha256`），在 GitHub Actions 上会踩两个坑：

1. **`actions/checkout@v4` 无法 checkout** —— runner 的 git 报
   `couldn't find remote ref <64位sha>` + `exit code 128`，且**整个 workflow 表现为 failure 但没有 job steps**（step 全是 skipped）。
   修复：升级到 **`actions/checkout@v7`** 并设置 **`fetch-depth: 0`**（完整 fetch，避免按单个 sha 拉取）。
2. **workflow 里的动态表达式会让 GitHub 判定无效**（表现为 run 的 `jobs: []`、workflow 名显示为文件路径）。
   本仓库改成**每个平台一组静态 step + `if: matrix.platform == '...'`**，不再用 `name: ${{ matrix.x }} (...)` 或 `shell: ${{ ... }}` 这类表达式。

> 结论：`checkout@v7 + fetch-depth: 0` + 静态 job 名 + 按平台拆 step，双端 CI 稳定通过
> （macOS `cargo check`/`clippy` 与 Windows `cargo check`/`clippy` 全部 success）。

### 7.2 推送与密钥

- Deploy key 私钥**不能带口令**（带口令的私钥在 `BatchMode` 下无法签名，表现为 `Server accepts key` 后紧跟 `Permission denied (publickey)`）。
  本机已换成无口令密钥 `~/.ssh/id_ed25519_dnsloom`，并在 `~/.ssh/config` 配了 `Host dnsloom` 别名（走 127.0.0.1:1080 代理）。
- `origin` 指向 `git@dnsloom:TakumiOnTheMoon/dnsloom.git`；推送命令：
  ```powershell
  $env:GIT_SSH_COMMAND='ssh -F C:/Users/wuhx/.ssh/config -i C:/Users/wuhx/.ssh/id_ed25519_dnsloom'
  git push origin main
  ```
- 仓库本地已设置 `user.name=TakumiOnTheMoon` / `user.email=takumionthemoon@outlook.com`（与初始 commit 一致）。

## 8. 环境要求

- Node.js ≥ 20、npm ≥ 10
- Rust stable ≥ 1.94（`tauri-plugin-shell` 2.6 要求；仅前端开发可不装）
- macOS 需 Xcode Command Line Tools；Windows 需 WebView2 Runtime（Win11 自带）
