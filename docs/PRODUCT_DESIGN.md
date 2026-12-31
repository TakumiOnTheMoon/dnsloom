# PRODUCT_DESIGN.md — DnsLoom 产品设计文档

## 1. 产品背景与核心价值

在使用 Surge / Clash (Mihomo) / 软路由的家庭或办公网络中，用户常面临以下痛点：

- 多上游 DNS（运营商/局域网、国内 DoH、跨境 DoH/DoT）配置分散、易引发抢答导致 DNS 泄漏；
- 独立部署 AdGuard Home / MosDNS 在其它盒子上会增加新的单点故障风险；
- MosDNS 性能强但纯 YAML 配置门槛高，缺少跨平台图形化界面与客户端对接模板。

**DnsLoom** 将 **MosDNS v5** 封装为轻量级桌面应用，与代理软件同机运行，提供"三池隔离配置 + 防泄漏策略 + 一键导出对接配置 + 实时日志与自检"的一站式体验。

## 2. 目标与非目标

### 目标（In Scope）

- 跨平台桌面应用（macOS Apple Silicon 优先，兼顾 Windows x64）。
- 零外部运行时依赖（打包 MosDNS Sidecar，常驻系统托盘/菜单栏）。
- 三组上游池可视化管理：`local_isp`（内网/Bootstrap）、`domestic_doh`（国内直连）、`overseas_doh`（跨境安全，支持代理隧道）。
- 严格防抢答分流路由（内网 → 类型过滤 → 缓存 → 国内白名单 → 海外兜底）。
- 一键生成 Surge `.sgmodule`、Clash/Mihomo `dns:` YAML、OpenWrt `dnsmasq` 配置。
- 内置纯 UDP 自检探针与 MosDNS 日志查看器。

### 非目标（Out of Scope）

- 不接管操作系统 DNS 或局域网 `53` 端口。
- 不替代 Surge / Clash 的代理节点管理与 Fake-IP 流量分流。
- 不做重型去广告订阅规则中心（仅保留轻量域名级分流与 `AAAA`/`HTTPS(TYPE65)` 过滤）。

## 3. 核心信息架构（5 Tab）

1. **总览**：服务运行状态（`stopped / starting / running / error`）、PID、监听地址、端口占用/归属探测（识别 mDNS 冲突）、Sidecar 就绪状态、快捷启停/重启/打开数据目录。
2. **上游池**：分 Tab 或分组编辑 `local_isp`、`domestic_doh`、`overseas_doh` 节点（地址、协议、启用开关、增删改）。
3. **防泄漏策略**：监听地址与端口、跨境池 `proxy_url`（SOCKS5 `host:port`）、屏蔽 `AAAA` / `TYPE65 (HTTPS)` 开关、国内直连域名清单、预览生成的 `mosdns.yaml`。
4. **配置导出**：一键切换 Surge / Clash-Mihomo / OpenWrt 模板，支持复制与另存为文件；当监听 `127.0.0.1` 时，软路由模板自动提示改为局域网 IP。
5. **日志与自检**：MosDNS 日志实时筛选（级别/关键字/自动滚动/清空）+ 4 项 DNS 自检探针（连通性 / 国内池 / 跨境池 / 过滤策略）及修复建议。

## 4. 视觉与交互原则

- **Apple Liquid Glass 材质**：窗口底层是环境光弥散画布（`--ambient-canvas` 多点径向渐变），
  上层所有卡片 / 顶栏 / 弹窗统一使用半透明毛玻璃（`backdrop-filter: blur() saturate()`，
  并配对 `-webkit-backdrop-filter` 以适配 macOS WKWebView）。
  三阶玻璃层级：`--glass-bg-subtle`（次级）/ `--glass-bg-panel`（卡片）/ `--glass-bg-elevated`（悬浮与弹窗），
  边缘以 1px `--glass-border` + 顶部内高光 `inset 0 1px 0 var(--glass-specular)` 模拟镜面反光。
- **Design Tokens 驱动**：所有配色、圆角、字号、间距、模糊度统一收敛在 `src/styles/tokens.css`；
  材质工具类（`.glass-panel` / `.glass-elevated` / `.glass-pill` / `.glass-button` / `.glass-input`）
  位于 `src/styles/glass.css`。两者均禁止出现硬编码色值，天然支持跟随系统及手动切换亮/暗主题。
- **降级与无障碍**：不支持 `backdrop-filter` 时回退为高不透明度实色；
  `prefers-reduced-transparency: reduce` 自动关闭模糊；`prefers-reduced-motion: reduce` 关闭呼吸灯等动效。
- **零歧义错误反馈**：端口被系统 mDNS 占用、跨境代理未启动或 YAML 生成失败时，必须给出可直接执行的修复建议。
- **常驻无感**：点击窗口关闭按钮默认隐藏至系统托盘；退出应用前必须清理子进程，不留僵尸进程。
