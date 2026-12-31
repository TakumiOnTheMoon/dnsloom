//! 一键导出客户端对接配置：Surge (.sgmodule) / Clash-Mihomo (dns YAML) / OpenWrt dnsmasq。
//!
//! 所有模板都以 DnsConfig.listen 解析出的 host/port 为准，保证「导出的配置」
//! 与「实际监听的地址」永远一致。

use crate::models::DnsConfig;

/// 导出目标类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportTarget {
    Surge,
    Clash,
    Openwrt,
}

/// 一次导出的结果（含建议文件名与 MIME）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub target: ExportTarget,
    /// 建议的文件名（含扩展名）
    pub file_name: String,
    /// 给用户的一行说明
    pub summary: String,
    /// 生成的内容
    pub content: String,
}

/// 从 listen 中取 host / port（解析失败回退默认值）
pub fn host_port(cfg: &DnsConfig) -> (String, u16) {
    cfg.listen_host_port()
}

/// 入口：按目标生成导出内容
pub fn export(cfg: &DnsConfig, target: ExportTarget) -> ExportResult {
    let (host, port) = host_port(cfg);
    match target {
        ExportTarget::Surge => ExportResult {
            target,
            file_name: "dnsloom-upstream.sgmodule".to_string(),
            summary: format!("Surge 模块：将上游 DNS 指向 {host}:{port}（保留 Fake-IP）"),
            content: surge_module(cfg, &host, port),
        },
        ExportTarget::Clash => ExportResult {
            target,
            file_name: "dnsloom-clash-dns.yaml".to_string(),
            summary: format!("Clash / Mihomo dns 片段：default-nameserver 指向 {host}:{port}"),
            content: clash_dns(cfg, &host, port),
        },
        ExportTarget::Openwrt => ExportResult {
            target,
            file_name: "dnsloom-dnsmasq.conf".to_string(),
            summary: format!("OpenWrt dnsmasq 片段：上游指向 {host}#{port}"),
            content: openwrt_dnsmasq(cfg, &host, port),
        },
    }
}

/// 是否仅监听回环（用于软路由导出时的警告）
pub fn is_loopback_only(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// ---------- Surge .sgmodule ----------
fn surge_module(cfg: &DnsConfig, host: &str, port: u16) -> String {
    let mut out = String::new();
    out.push_str("#!name=DnsLoom Upstream DNS\n");
    out.push_str("#!desc=Route Surge upstream DNS queries to local DnsLoom (anti-leak multi-pool)\n");
    out.push_str("#!system=mac\n\n");
    out.push_str("# 由 DnsLoom 生成，请在 Surge 中安装本模块。\n");
    out.push_str(&format!("# 当前 DnsLoom 监听: {host}:{port}\n\n"));

    out.push_str("[General]\n");
    out.push_str(&format!("dns-server = {host}:{port}\n"));
    out.push_str("# encrypted-dns-server 留空：避免 Surge 绕过 DnsLoom 直连加密 DNS。\n");
    out.push_str("encrypted-dns-server =\n");
    out.push_str(
        "always-real-ip = *.local, *.lan, *.home.arpa, *.apple.com, *.icloud.com, *.push.apple.com\n\n",
    );

    out.push_str("# 注意事项：\n");
    out.push_str("# 1) 请确认代理端口允许本机连接；否则 DnsLoom 的跨境池无法走代理隧道。\n");
    out.push_str("# 2) 不要把 DnsLoom 上游 DoH 的 IP 加入 Surge 的全局直连，避免回环。\n");
    out.push_str("# 3) 本模块只改上游 DNS，不启用 Fake-IP，Surge 原有分流规则保持不变。\n");

    if cfg.leak_protection.proxy_url.is_some() {
        if let Some(proxy) = cfg.leak_protection.proxy_url.as_deref() {
            out.push_str(&format!("# 4) 当前跨境池代理: {}\n", proxy.trim()));
        }
    }
    out
}

/// ---------- Clash / Mihomo dns ----------
fn clash_dns(cfg: &DnsConfig, host: &str, port: u16) -> String {
    let mut out = String::new();
    out.push_str("# DnsLoom 生成的 Clash / Mihomo dns 配置片段\n");
    out.push_str("# 把它合并进你的 config.yaml（不要整文件覆盖）\n");
    out.push_str(&format!("# 监听地址: {host}:{port}\n\n"));

    out.push_str("dns:\n");
    out.push_str("  enable: true\n");
    out.push_str("  enhanced-mode: fake-ip\n");
    out.push_str("  default-nameserver:\n");
    out.push_str(&format!("    - \"{host}:{port}\"\n"));
    out.push_str("  nameserver:\n");
    out.push_str(&format!("    - \"{host}:{port}\"\n"));
    out.push_str("# fallback 留空：分流与防抢答已由 DnsLoom 三池统一接管\n");
    out.push_str("  fallback: []\n");
    out.push_str("  fake-ip-filter:\n");
    for pattern in [
        "*.lan",
        "*.local",
        "*.home.arpa",
        "*.apple.com",
        "*.icloud.com",
        "*.push.apple.com",
        "*.msftconnecttest.com",
        "*.msftncsi.com",
    ] {
        out.push_str(&format!("    - \"{pattern}\"\n"));
    }
    if let Some(proxy) = cfg.leak_protection.proxy_url.as_deref() {
        out.push_str(&format!(
            "\n# 提示：DnsLoom 跨境池走代理 {} ，请确保该端口在 Clash 中可被本机访问。\n",
            proxy.trim()
        ));
    }
    out
}

/// ---------- OpenWrt / dnsmasq ----------
fn openwrt_dnsmasq(cfg: &DnsConfig, host: &str, port: u16) -> String {
    let mut out = String::new();
    out.push_str("# DnsLoom 生成的 OpenWrt / dnsmasq 上游配置片段\n");
    out.push_str(&format!("# DnsLoom 监听: {host}:{port}\n\n"));

    if is_loopback_only(host) {
        out.push_str(
            "# ⚠️ 警告：当前仅监听本机回环，软路由访问请将监听地址改为局域网 IP\n",
        );
        out.push_str("#    （如 0.0.0.0:");
        out.push_str(&port.to_string());
        out.push_str(" 或 Mac 的 LAN IP:port），并在 DnsLoom「防泄漏策略」中修改。\n\n");
    }

    out.push_str("# ---- 方式 A：uci 命令（推荐） ----\n");
    out.push_str("# uci set dhcp.@dnsmasq[0].noresolv=1\n");
    out.push_str(&format!("# uci add_list dhcp.@dnsmasq[0].server='{host}#{port}'\n"));
    out.push_str("# uci commit dhcp\n");
    out.push_str("# /etc/init.d/dnsmasq restart\n\n");

    out.push_str("# ---- 方式 B：/etc/dnsmasq.conf 追加 ----\n");
    out.push_str("no-resolv\n");
    out.push_str(&format!("server={host}#{port}\n"));
    out.push_str("# 可选：禁止 DHCP 下发其它 DNS，避免客户端绕过 DnsLoom\n");
    out.push_str("# dhcp-option=option:dns-server,\n");

    if cfg.leak_protection.proxy_url.is_some() {
        out.push_str("\n# 提示：DnsLoom 跨境池绑定代理隧道，请在 DnsLoom 所在机器上保持代理运行。\n");
    }
    out
}
