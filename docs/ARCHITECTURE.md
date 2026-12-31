# ARCHITECTURE.md — DnsLoom 研发架构设计文档

## 1. 分层架构

```text
┌──────────────────────────────────────────────────────────┐
│  Vue 3 + TypeScript + Vite (WebView UI)                  │
│  App.vue / StatusCard / PoolEditor / AntiLeak / Export   │
│  LogViewer / SelfTestPanel  +  src/styles/tokens.css     │
└──────────────────────────┬───────────────────────────────┘
                           │ Tauri IPC (invoke / events)
┌──────────────────────────▼───────────────────────────────┐
│  Tauri v2 Rust Backend (src-tauri/src/)                  │
│  - commands/: health / config / service / export /       │
│               logs / probe / system                      │
│  - core/: mosdns_gen / supervisor / exporters / probe    │
│  - models.rs (引擎无关 DnsConfig) & config.rs (跨平台路径)│
└──────────────────────────┬───────────────────────────────┘
                           │ std/tokio Process + YAML + UDP
┌──────────────────────────▼───────────────────────────────┐
│  MosDNS v5 Sidecar (src-tauri/binaries/mosdns-<triple>)  │
│  DNS 监听: 127.0.0.1:5335 (UDP/TCP)  |  API: :9091       │
│  日志: app_data_dir()/logs/mosdns.log                    │
└──────────────────────────────────────────────────────────┘
```

## 2. 数据流与生命周期

1. **配置流**：UI 编辑 → `save_dns_config_and_sync` → 校验 `DnsConfig::validate()` → 持久化 JSON → 调用 `mosdns_gen::render_yaml()` → 写入 `app_data_dir()/runtime/mosdns.yaml`。
2. **托管流（`supervisor.rs`）**：
   - 状态机：`stopped` → `starting` → `running` →（异常退出）`crashed` → 指数退避重启（1s / 3s / 5s，最多 3 次）→ `error`。
   - 启动后执行最长 3s 的 TCP/UDP 就绪探测。
   - 状态变更通过 Tauri 事件 `dnsloom://service-status` 广播至前端与系统托盘。
   - 收到 `RunEvent::Exit` 时强制终止子进程并 `wait()`。
3. **DNS 防抢答查询流（`mosdns_gen.rs`）**：
   - `udp_server` / `tcp_server` → `main_sequence`
   - Step 1：局域网后缀（`local`, `lan`, `home.arpa`, `arpa`）→ `goto forward_local_isp_seq`
   - Step 2：按策略拒绝 `TYPE65 (HTTPS)` / `AAAA`
   - Step 3：`lazy_cache` 命中即返回
   - Step 4a：命中 GeoSite 海外代理集（`qname $geosite_proxy`）→ `goto forward_overseas_doh_seq`
   - Step 4b：命中 GeoSite 国内直连集（`qname $geosite_cn`）→ `goto forward_domestic_doh_seq`
   - Step 4c：命中 `domestic_domains` / 路由规则 → `goto forward_domestic_doh_seq`
   - Step 4d：Fallback 兜底 → `goto forward_overseas_doh_seq`（节点配置 `socks5: "host:port"`）
   - **规则集优雅降级**：`use_geosite_rules` 为真但 `runtime/rules/geosite_cn.txt` 不存在时，
     跳过 `domain_set` 插件并在 YAML 顶部注释说明（MosDNS 对缺失的 `files` 会 FATAL，绝不可生成无效引用）。

## 3. Tauri IPC 命令清单（与 `src/api/tauri.ts` 一一对应）

| 分类 | Rust Command | 职责 |
|---|---|---|
| 健康检查 | `check_health` | OS/架构、Sidecar 版本、端口占用与 mDNS 归属判定 |
| 配置管理 | `load_dns_config` / `save_dns_config` / `save_dns_config_and_sync` | 读写并校验 `DnsConfig`、同步渲染 YAML |
| 配置校验 | `preview_mosdns_yaml` / `validate_dns_config` | 预览生成的 `mosdns.yaml`、返回校验错误 |
| 服务托管 | `start_dns` / `stop_dns` / `restart_dns` / `get_service_status` | 控制 Sidecar 生命周期与查询状态 |
| 配置导出 | `export_client_config` / `save_export_file` | 生成/落盘 Surge、Clash、OpenWrt 模板 |
| 日志与自检 | `read_mosdns_logs` / `clear_mosdns_logs` / `run_dns_self_test` | 日志检索/清空与 4 项纯 Rust UDP 探针 |
| 系统辅助 | `open_runtime_dir` | 跨平台打开 `app_data_dir()` 及其子目录 |
| 开机自启 | `get_autostart_enabled` / `set_autostart_enabled` | 读取 / 开关系统登录自启（`tauri-plugin-autostart`，静默 `--silent`） |
| 配置备份 | `export_config_json` / `import_config_json` | 导出 `dnsloom.config.v1` 备份；导入前强制 `validate()`，失败不覆盖 |
| GeoSite 规则集 | `get_ruleset_status` / `update_rulesets` / `clear_rulesets` | 查询 / 下载更新 / 清空 `runtime/rules/geosite_*.txt`；更新后按需重启使规则生效 |

*(注：增删改命令时必须同步更新本表与 `src/api/tauri.ts`。当前共 23 个命令。)*

## 4. 安全与跨平台设计

- Sidecar 二进制通过 `tauri.conf.json` 的 `bundle.externalBin: ["binaries/mosdns"]` 声明，构建时按 Target Triple 自动匹配。
- `open_runtime_dir` 对 `subdir` 参数实行白名单校验（仅允许 `"logs"` / `"runtime"`），防路径穿越。
- 日志读取仅限 `app_data_dir()/logs/mosdns.log`，不接受任意文件路径参数。
