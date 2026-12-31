//! MosDNS v5 防泄漏 YAML 生成器。
//!
//! 实测确认的 mosdns v5.3.4 sequence 语法要点：
//! - `exec: $tag` 调用可执行插件（forward / cache 等）
//! - `exec: goto seq_tag` 只能跳转到 **sequence** 类型插件
//! - `matches: "qname suffix cn"` / `"qtype 28"` 做条件匹配
//! - `exec: reject` / `exec: reject 3` 拒绝查询
//! - forward 的 upstream 支持 `addr` 与 `socks5`（值为 host:port）
//!
//! 防泄漏铁律：
//! 1. 三组上游池严格隔离，绝不并发查询国内与国外（避免抢答 / 泄漏）。
//! 2. 跨境加密池若配置了 `proxy_url`，每个上游都写入 socks5 代理，绝不直连。
//! 3. 局域网域名只走本地池；未知域名兜底只走跨境加密池。

use std::path::Path;

use crate::core::ruleset;
use crate::models::{DnsConfig, PoolId, Upstream, UpstreamPool, UpstreamTransport};

/// 已解析出的可用规则集（绝对路径，正斜杠形式，便于直接写入 YAML）
#[derive(Debug, Default, Clone)]
pub struct ResolvedRules {
    pub cn: Option<String>,
    pub proxy: Option<String>,
}

/// 生成 mosdns.yaml 的完整文本（不启用 GeoSite 规则集）。
/// 保留该签名以兼容既有调用方。
pub fn render_yaml(cfg: &DnsConfig) -> String {
    render_yaml_with_rules(cfg, None)
}

/// 解析可用的 GeoSite 规则集：
/// - 仅在 `use_geosite_rules == true` 且规则文件确实存在且非空时才启用；
/// - 否则返回空（调用方会优雅回退到手动 `domestic_domains` 列表）。
pub fn resolve_rules(cfg: &DnsConfig, rules_dir: Option<&Path>) -> ResolvedRules {
    if !cfg.leak_protection.use_geosite_rules {
        return ResolvedRules::default();
    }
    let Some(dir) = rules_dir else {
        return ResolvedRules::default();
    };

    let mut out = ResolvedRules::default();
    if ruleset::is_usable(dir, ruleset::CN_FILE) {
        out.cn = Some(yaml_path(&dir.join(ruleset::CN_FILE)));
    }
    if ruleset::is_usable(dir, ruleset::PROXY_FILE) {
        out.proxy = Some(yaml_path(&dir.join(ruleset::PROXY_FILE)));
    }
    out
}

/// 把路径转成 YAML 友好形式（统一正斜杠，避免 Windows 反斜杠转义问题）
fn yaml_path(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

/// 生成 mosdns.yaml 的完整文本，并按需挂载 GeoSite 规则集。
pub fn render_yaml_with_rules(cfg: &DnsConfig, rules_dir: Option<&Path>) -> String {
    let mut out = String::new();
    let rules = resolve_rules(cfg, rules_dir);

    // ---------- 顶部：日志 + API ----------
    out.push_str("# ============================================================\n");
    out.push_str("#  DnsLoom 自动生成的 MosDNS v5 配置，请勿手工编辑\n");
    out.push_str("#  重新生成：在 DnsLoom 中保存配置或重启服务\n");
    out.push_str("# ============================================================\n");
    if cfg.leak_protection.use_geosite_rules && rules.cn.is_none() {
        out.push_str(
            "# 注意：已开启 GeoSite 智能分流，但未找到可用的 runtime/rules/geosite_cn.txt，\n",
        );
        out.push_str("#       本次已优雅回退到手动 domestic_domains 列表（不影响服务启动）。\n");
    }
    out.push('\n');

    out.push_str("log:\n");
    out.push_str(&format!("  level: {}\n", normalize_log_level(&cfg.log_level)));
    out.push_str("  file: mosdns.log\n\n");

    out.push_str("api:\n");
    out.push_str(&format!("  http: 127.0.0.1:{}\n\n", cfg.api_port));

    out.push_str("plugins:\n");

    // ---------- GeoSite 规则集（domain_set） ----------
    if let Some(cn) = rules.cn.as_deref() {
        out.push_str("  - tag: geosite_cn\n");
        out.push_str("    type: domain_set\n");
        out.push_str("    args:\n");
        out.push_str("      files:\n");
        out.push_str(&format!("        - \"{}\"\n\n", escape_yaml(cn)));
    }
    if let Some(proxy) = rules.proxy.as_deref() {
        out.push_str("  - tag: geosite_proxy\n");
        out.push_str("    type: domain_set\n");
        out.push_str("    args:\n");
        out.push_str("      files:\n");
        out.push_str(&format!("        - \"{}\"\n\n", escape_yaml(proxy)));
    }

    // ---------- 三组 forward 插件 ----------
    push_forward_pool(&mut out, "forward_local_isp", cfg, PoolId::LocalIsp, None, false);
    push_forward_pool(&mut out, "forward_domestic_doh", cfg, PoolId::DomesticDoh, None, true);

    // 跨境池：如果有 proxy_url，则每个上游都走 socks5 隧道
    let overseas_proxy = cfg
        .leak_protection
        .proxy_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_socks5);
    push_forward_pool(
        &mut out,
        "forward_overseas_doh",
        cfg,
        PoolId::OverseasDoh,
        overseas_proxy.as_deref(),
        true,
    );

    // ---------- 缓存 ----------
    out.push_str("  - tag: lazy_cache\n");
    out.push_str("    type: cache\n");
    out.push_str("    args:\n");
    out.push_str("      size: 4096\n");
    out.push_str("      lazy_cache_ttl: 86400\n\n");

    // ---------- 主路由序列 ----------
    push_main_sequence(&mut out, cfg, &rules);

    // ---------- 入口服务器 ----------
    let listen = cfg.listen.trim();
    out.push_str("  - tag: udp_server\n");
    out.push_str("    type: udp_server\n");
    out.push_str("    args:\n");
    out.push_str("      entry: main_sequence\n");
    out.push_str(&format!("      listen: {listen}\n\n"));

    out.push_str("  - tag: tcp_server\n");
    out.push_str("    type: tcp_server\n");
    out.push_str("    args:\n");
    out.push_str("      entry: main_sequence\n");
    out.push_str(&format!("      listen: {listen}\n"));

    out
}

/// 归一化日志级别（mosdns 只认 error/warn/info/debug）
fn normalize_log_level(level: &str) -> &str {
    match level.trim().to_lowercase().as_str() {
        "error" => "error",
        "warn" | "warning" => "warn",
        "debug" => "debug",
        _ => "info",
    }
}

/// 把 `socks5://127.0.0.1:6153` 归一化成 mosdns 期望的 `127.0.0.1:6153`
fn normalize_socks5(proxy: &str) -> String {
    let p = proxy.trim();
    let p = p
        .strip_prefix("socks5://")
        .or_else(|| p.strip_prefix("socks5h://"))
        .or_else(|| p.strip_prefix("http://"))
        .or_else(|| p.strip_prefix("https://"))
        .unwrap_or(p);
    p.trim_end_matches('/').to_string()
}

/// 一个 forward 插件的渲染
fn push_forward_pool(
    out: &mut String,
    tag: &str,
    cfg: &DnsConfig,
    pool_id: PoolId,
    proxy: Option<&str>,
    concurrent: bool,
) {
    let upstreams: Vec<&Upstream> = cfg.enabled_upstreams(pool_id);
    let pool: Option<&UpstreamPool> = cfg.pool(pool_id);

    out.push_str(&format!("  - tag: {tag}\n"));
    out.push_str("    type: forward\n");
    out.push_str("    args:\n");
    out.push_str("      upstreams:\n");

    if upstreams.is_empty() {
        // 占位上游，避免生成空的 upstreams 导致 mosdns 初始化失败
        out.push_str("        - addr: \"223.5.5.5:53\"\n");
    } else {
        for u in &upstreams {
            let addr = upstream_addr(u);
            out.push_str(&format!("        - addr: \"{}\"\n", escape_yaml(&addr)));
            if let Some(proxy) = proxy {
                out.push_str(&format!("          socks5: \"{}\"\n", escape_yaml(proxy)));
            }
        }
    }

    // 严格分流的池不并发；国内池按配置并发
    if concurrent {
        let n = pool.map(|p| p.concurrent).unwrap_or(2).max(1);
        out.push_str(&format!("      concurrent: {n}\n"));
    } else {
        out.push_str("      concurrent: 1\n");
    }
    out.push('\n');
}

/// 把上游模型转成 mosdns 能识别的地址字符串。
fn upstream_addr(u: &Upstream) -> String {
    let addr = u.address.trim().to_string();
    match u.transport {
        UpstreamTransport::Doh => {
            if addr.starts_with("https://") {
                addr
            } else {
                format!("https://{addr}")
            }
        }
        UpstreamTransport::Dot => {
            if addr.starts_with("tls://") {
                addr
            } else {
                format!("tls://{addr}")
            }
        }
        UpstreamTransport::Udp | UpstreamTransport::Tcp => addr,
    }
}

/// 主路由序列：按「局域网 → 类型过滤 → 缓存 → 规则集 → 国内 → 海外兜底」严格排序。
///
/// 注意：mosdns 的 `goto` 只能指向 sequence 插件，因此这里把三个 forward
/// 包成 `*_seq` 子序列后用 `goto` 跳转；缓存与 forward 用 `exec: $tag` 调用。
fn push_main_sequence(out: &mut String, cfg: &DnsConfig, rules: &ResolvedRules) {
    // 三个子序列壳，便于用 goto 跳转
    for tag in [
        "forward_local_isp",
        "forward_domestic_doh",
        "forward_overseas_doh",
    ] {
        out.push_str(&format!("  - tag: {tag}_seq\n"));
        out.push_str("    type: sequence\n");
        out.push_str("    args:\n");
        out.push_str(&format!("      - exec: ${tag}\n\n"));
    }

    out.push_str("  - tag: main_sequence\n");
    out.push_str("    type: sequence\n");
    out.push_str("    args:\n");

    // Step 1: 局域网域名 → 只走本地池
    out.push_str("      # Step 1: 局域网后缀，只走本地/运营商池\n");
    out.push_str("      - matches: \"qname suffix local lan home.arpa arpa\"\n");
    out.push_str("        exec: goto forward_local_isp_seq\n");
    out.push_str("      - matches: \"qname suffix local lan home.arpa arpa\"\n");
    out.push_str("        exec: accept\n");

    // Step 2: 类型过滤
    if cfg.leak_protection.block_aaaa_for_overseas {
        out.push_str("\n      # Step 2: 屏蔽 AAAA（减少 IPv6 直连泄漏）\n");
        out.push_str("      - matches: \"qtype 28\"\n");
        out.push_str("        exec: reject\n");
    }
    if cfg.leak_protection.block_https_record {
        out.push_str("\n      # Step 2b: 屏蔽 HTTPS/SVCB（TYPE65）\n");
        out.push_str("      - matches: \"qtype 65\"\n");
        out.push_str("        exec: reject\n");
    }

    // Step 3: 缓存
    out.push_str("\n      # Step 3: 命中缓存直接返回\n");
    out.push_str("      - exec: $lazy_cache\n");
    out.push_str("      - exec: accept\n");

    // Step 4a: GeoSite 海外代理集 → 优先走跨境加密池（避免被国内集误判）
    if rules.proxy.is_some() {
        out.push_str("\n      # Step 4a: GeoSite 海外代理集，优先走跨境加密 DoH\n");
        out.push_str("      - matches: \"qname $geosite_proxy\"\n");
        out.push_str("        exec: goto forward_overseas_doh_seq\n");
    }

    // Step 4b: GeoSite 国内直连集 → 只走国内池
    if rules.cn.is_some() {
        out.push_str("\n      # Step 4b: GeoSite 国内直连集，只走国内 DoH\n");
        out.push_str("      - matches: \"qname $geosite_cn\"\n");
        out.push_str("        exec: goto forward_domestic_doh_seq\n");
    }

    // Step 4c: 手动直连规则（domestic_domains + 路由规则）→ 只走国内池（严格不并发）
    let matchers = domestic_matchers(cfg);
    out.push_str("\n      # Step 4c: 命中手动直连规则，只走国内 DoH（严格分流，不与境外并发）\n");
    for m in &matchers {
        out.push_str(&format!("      - matches: \"{}\"\n", escape_yaml(m)));
        out.push_str("        exec: goto forward_domestic_doh_seq\n");
    }

    // Step 4d: 兜底 → 只走跨境加密池
    out.push_str("\n      # Step 4d: 兜底，只走跨境加密 DoH（走 socks5 隧道，绝不直连）\n");
    out.push_str("      - exec: goto forward_overseas_doh_seq\n");
    out.push_str("      - exec: accept\n");
}

/// 国内直连的匹配表达式集合
fn domestic_matchers(cfg: &DnsConfig) -> Vec<String> {
    let mut list = vec!["qname suffix cn".to_string()];

    for d in &cfg.leak_protection.domestic_domains {
        let d = d.trim();
        if !d.is_empty() && !list.contains(&format!("qname suffix {d}")) {
            list.push(format!("qname suffix {d}"));
        }
    }
    for r in cfg
        .rules
        .iter()
        .filter(|r| r.enabled && r.target_pool == PoolId::DomesticDoh)
    {
        if let Some(m) = rule_expr_to_matcher(&r.expr) {
            if !list.contains(&m) {
                list.push(m);
            }
        }
    }
    list
}

/// 把 DnsLoom 的规则表达式转成 mosdns sequence 的 matches 片段。
fn rule_expr_to_matcher(expr: &str) -> Option<String> {
    let e = expr.trim();
    if let Some(domain) = e.strip_prefix("domain:") {
        return Some(format!("qname full {domain}"));
    }
    if let Some(suffix) = e.strip_prefix("domain-suffix:") {
        return Some(format!("qname suffix {suffix}"));
    }
    if let Some(kw) = e.strip_prefix("keyword:") {
        return Some(format!("qname keyword {kw}"));
    }
    // geosite:* 由国内池默认的 qname suffix cn 覆盖，这里不重复添加
    if e.starts_with("geosite:") {
        return None;
    }
    if e.is_empty() {
        None
    } else {
        Some(format!("qname suffix {e}"))
    }
}

/// 简单转义 YAML 双引号字符串内容
fn escape_yaml(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
