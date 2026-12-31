//! 引擎无关的 DNS 配置模型。
//! 字段与前端 src/types/dns.ts 一一对应，序列化为 snake_case。

use serde::{Deserialize, Serialize};

/// 上游池标识
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolId {
    /// 本地 / 运营商 DNS
    LocalIsp,
    /// 国内 DoH
    DomesticDoh,
    /// 跨境加密 DoH / DoT
    OverseasDoh,
}

/// 上游传输协议
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpstreamTransport {
    Udp,
    Tcp,
    Doh,
    Dot,
}

/// 单个上游服务器
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Upstream {
    pub id: String,
    pub name: String,
    /// udp/tcp 为 host:port；doh 为 https:// 开头；dot 为 tls:// 开头
    pub address: String,
    pub transport: UpstreamTransport,
    /// 仅 overseas_doh 生效：绑定本地代理端口（如 127.0.0.1:7890）
    #[serde(default)]
    pub proxy: Option<String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_weight")]
    pub weight: u32,
}

/// 上游池
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamPool {
    pub id: PoolId,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub upstreams: Vec<Upstream>,
    #[serde(default = "default_concurrent")]
    pub concurrent: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// 路由规则
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteRule {
    pub id: String,
    /// 规则表达式：geosite:cn / domain:example.com / keyword:xxx
    pub expr: String,
    pub target_pool: PoolId,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// 防泄漏策略开关
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeakProtection {
    #[serde(default = "default_true")]
    pub block_plain_dns: bool,
    #[serde(default = "default_true")]
    pub anti_hijack: bool,
    #[serde(default = "default_true")]
    pub strict_response_source: bool,
    #[serde(default = "default_true")]
    pub force_encrypted_overseas: bool,
    /// 跨境加密池使用的本地代理隧道（如 socks5://127.0.0.1:6153）。
    /// 配置后海外上游的查询一律走这条隧道，绝不直连泄漏。
    #[serde(default)]
    pub proxy_url: Option<String>,
    /// 是否对海外域名屏蔽 AAAA 记录（减少 IPv6 直连泄漏）
    #[serde(default)]
    pub block_aaaa_for_overseas: bool,
    /// 是否屏蔽 HTTPS/SVCB（TYPE65），避免客户端绕过本地解析
    #[serde(default)]
    pub block_https_record: bool,
    /// 附加的国内直连域名（每行一条，domain-suffix 匹配）
    #[serde(default)]
    pub domestic_domains: Vec<String>,
    /// 是否启用 GeoSite 规则集（`runtime/rules/geosite_cn.txt` 等）参与分流
    #[serde(default)]
    pub use_geosite_rules: bool,
    /// 规则集下载镜像前缀（如 `https://ghproxy.net/`）；留空则直连上游源
    #[serde(default)]
    pub ruleset_mirror: Option<String>,
}

impl Default for LeakProtection {
    fn default() -> Self {
        Self {
            block_plain_dns: true,
            anti_hijack: true,
            strict_response_source: true,
            force_encrypted_overseas: true,
            proxy_url: None,
            block_aaaa_for_overseas: false,
            block_https_record: false,
            domestic_domains: Vec::new(),
            use_geosite_rules: false,
            ruleset_mirror: None,
        }
    }
}

/// 完整 DNS 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    /// 监听地址（默认 127.0.0.1:5335，规避 mDNS 对 5353 的占用）
    #[serde(default = "default_listen")]
    pub listen: String,
    #[serde(default = "default_api_port")]
    pub api_port: u16,
    #[serde(default)]
    pub pools: Vec<UpstreamPool>,
    #[serde(default)]
    pub rules: Vec<RouteRule>,
    #[serde(default)]
    pub leak_protection: LeakProtection,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// 应用启动时是否自动拉起 DNS 服务（默认关闭；v0.2.0 新增，旧配置缺该字段时按 false 处理）
    #[serde(default)]
    pub auto_start_dns: bool,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            version: default_version(),
            listen: default_listen(),
            api_port: default_api_port(),
            pools: default_pools(),
            rules: default_rules(),
            leak_protection: LeakProtection::default(),
            log_level: default_log_level(),
            auto_start_dns: false,
        }
    }
}

fn default_version() -> u32 {
    1
}

fn default_listen() -> String {
    crate::config::LISTEN_ADDR.to_string()
}

fn default_api_port() -> u16 {
    crate::config::API_PORT
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_timeout_ms() -> u32 {
    3_000
}

fn default_weight() -> u32 {
    1
}

fn default_concurrent() -> u32 {
    2
}

fn default_true() -> bool {
    true
}

/// 默认三池配置：local_isp / domestic_doh / overseas_doh
pub fn default_pools() -> Vec<UpstreamPool> {
    vec![
        UpstreamPool {
            id: PoolId::LocalIsp,
            label: "本地 / 运营商 DNS".into(),
            description: "系统默认 DNS 与运营商 DNS，用于国内直连域名".into(),
            upstreams: vec![Upstream {
                id: "isp_main".into(),
                name: "运营商 DNS".into(),
                address: "223.5.5.5:53".into(),
                transport: UpstreamTransport::Udp,
                proxy: None,
                timeout_ms: default_timeout_ms(),
                enabled: true,
                weight: default_weight(),
            }],
            concurrent: default_concurrent(),
            enabled: true,
        },
        UpstreamPool {
            id: PoolId::DomesticDoh,
            label: "国内 DoH".into(),
            description: "国内公共 DoH，规避运营商劫持".into(),
            upstreams: vec![
                Upstream {
                    id: "dnspod_doh".into(),
                    name: "DNSPod DoH".into(),
                    address: "https://doh.pub/dns-query".into(),
                    transport: UpstreamTransport::Doh,
                    proxy: None,
                    timeout_ms: default_timeout_ms(),
                    enabled: true,
                    weight: default_weight(),
                },
                Upstream {
                    id: "alidns_doh".into(),
                    name: "阿里 DoH".into(),
                    address: "https://dns.alidns.com/dns-query".into(),
                    transport: UpstreamTransport::Doh,
                    proxy: None,
                    timeout_ms: default_timeout_ms(),
                    enabled: true,
                    weight: default_weight(),
                },
            ],
            concurrent: default_concurrent(),
            enabled: true,
        },
        UpstreamPool {
            id: PoolId::OverseasDoh,
            label: "跨境加密 DoH / DoT".into(),
            description: "跨境加密上游，可绑定本地代理端口防止泄漏".into(),
            upstreams: vec![
                Upstream {
                    id: "cloudflare_doh".into(),
                    name: "Cloudflare DoH".into(),
                    address: "https://1.1.1.1/dns-query".into(),
                    transport: UpstreamTransport::Doh,
                    proxy: Some("127.0.0.1:7890".into()),
                    timeout_ms: default_timeout_ms(),
                    enabled: true,
                    weight: default_weight(),
                },
                Upstream {
                    id: "google_doh".into(),
                    name: "Google DoH".into(),
                    address: "https://dns.google/dns-query".into(),
                    transport: UpstreamTransport::Doh,
                    proxy: Some("127.0.0.1:7890".into()),
                    timeout_ms: default_timeout_ms(),
                    enabled: true,
                    weight: default_weight(),
                },
            ],
            concurrent: default_concurrent(),
            enabled: true,
        },
    ]
}

/// 默认分流规则：国内走国内池，其余走跨境加密池
pub fn default_rules() -> Vec<RouteRule> {
    vec![
        RouteRule {
            id: "rule_cn".into(),
            expr: "geosite:cn".into(),
            target_pool: PoolId::DomesticDoh,
            note: Some("国内域名走国内 DoH".into()),
            enabled: true,
        },
        RouteRule {
            id: "rule_local".into(),
            expr: "domain-suffix:local".into(),
            target_pool: PoolId::LocalIsp,
            note: Some("本地域名走运营商 DNS".into()),
            enabled: true,
        },
        RouteRule {
            id: "rule_overseas".into(),
            expr: "geosite:geolocation-!cn".into(),
            target_pool: PoolId::OverseasDoh,
            note: Some("境外域名走跨境加密 DoH".into()),
            enabled: true,
        },
    ]
}

impl DnsConfig {
    /// 取指定池（不存在则返回 None）
    pub fn pool(&self, id: PoolId) -> Option<&UpstreamPool> {
        self.pools.iter().find(|p| p.id == id)
    }

    /// 取指定池中所有已启用上游
    pub fn enabled_upstreams(&self, id: PoolId) -> Vec<&Upstream> {
        self.pool(id)
            .map(|p| p.upstreams.iter().filter(|u| u.enabled).collect())
            .unwrap_or_default()
    }

    /// 解析监听地址为 (host, port)，解析失败回退到默认值
    pub fn listen_host_port(&self) -> (String, u16) {
        match self.listen.rsplit_once(':') {
            Some((host, port)) => {
                let port = port.parse::<u16>().unwrap_or(crate::config::LISTEN_PORT);
                (host.to_string(), port)
            }
            None => (crate::config::LISTEN_HOST.to_string(), crate::config::LISTEN_PORT),
        }
    }

    /// 基础校验：返回面向用户的错误信息列表（空表示通过）
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        let (host, port) = self.listen_host_port();
        if port == 53 {
            errors.push("监听端口不能是 53（会破坏 Surge Fake-IP 与系统解析）。".to_string());
        }
        if port == 0 {
            errors.push("监听端口无效。".to_string());
        }
        if host.trim().is_empty() {
            errors.push("监听地址不能为空。".to_string());
        }
        if self.api_port == port {
            errors.push("API 端口与 DNS 监听端口不能相同。".to_string());
        }

        // 三池最少要有可用上游
        for (id, label) in [
            (PoolId::LocalIsp, "本地/运营商 DNS 池"),
            (PoolId::DomesticDoh, "国内 DoH 池"),
            (PoolId::OverseasDoh, "跨境加密 DoH 池"),
        ] {
            if self.enabled_upstreams(id).is_empty() {
                errors.push(format!("{label} 没有已启用的上游，请在「上游池」中至少启用一个。"));
            }
        }

        // 地址格式校验
        for pool in &self.pools {
            for u in pool.upstreams.iter().filter(|u| u.enabled) {
                let addr = u.address.trim();
                if addr.is_empty() {
                    errors.push(format!("上游「{}」缺少地址。", u.name));
                    continue;
                }
                match u.transport {
                    UpstreamTransport::Doh => {
                        if !addr.starts_with("https://") {
                            errors.push(format!(
                                "上游「{}」是 DoH，地址需以 https:// 开头（当前：{addr}）",
                                u.name
                            ));
                        }
                    }
                    UpstreamTransport::Dot => {
                        if !addr.starts_with("tls://") && !addr.contains(":") {
                            errors.push(format!(
                                "上游「{}」是 DoT，地址应为 tls:// 或 host:port（当前：{addr}）",
                                u.name
                            ));
                        }
                    }
                    UpstreamTransport::Udp | UpstreamTransport::Tcp => {
                        if !addr.contains(':') {
                            errors.push(format!(
                                "上游「{}」是 {}，地址应为 host:port（当前：{addr}）",
                                u.name,
                                if u.transport == UpstreamTransport::Udp { "UDP" } else { "TCP" }
                            ));
                        }
                    }
                }
            }
        }

        // 代理 URL 格式
        if let Some(proxy) = &self.leak_protection.proxy_url {
            let p = proxy.trim();
            if !p.is_empty()
                && !(p.starts_with("socks5://") || p.starts_with("http://") || p.starts_with("https://"))
            {
                errors.push(
                    "代理地址需以 socks5:// 或 http:// 开头（例如 socks5://127.0.0.1:6153）。"
                        .to_string(),
                );
            }
        }

        errors
    }
}

/// Sidecar 运行状态（commands/service.rs 的 get_service_status 返回）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Stopped,
    Starting,
    Running,
    Error,
    Crashed,
}

/// 上报给前端的服务状态
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub state: ServiceState,
    pub pid: Option<u32>,
    pub uptime_secs: u64,
    pub last_error: Option<String>,
    pub restart_count: u32,
    /// 当前生效的监听地址（来自 DnsConfig.listen）
    pub listen: String,
    /// 当前生效的 API 端口
    pub api_port: u16,
    /// 生成的 mosdns.yaml 路径
    pub config_path: String,
}


