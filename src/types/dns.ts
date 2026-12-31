/**
 * DnsLoom DNS 上游池与路由规则类型定义。
 * 与 Rust 侧 src-tauri/src/models.rs 保持一一对应（serde 使用 snake_case）。
 */

/** 上游池标识 */
export type PoolId = 'local_isp' | 'domestic_doh' | 'overseas_doh';

/** 上游传输协议 */
export type UpstreamTransport = 'udp' | 'tcp' | 'doh' | 'dot';

/** 单个上游服务器 */
export interface Upstream {
  id: string;
  name: string;
  /** 已规范化地址：udp/tcp 为 host:port，doh 为 https:// 开头，dot 为 tls:// 开头 */
  address: string;
  transport: UpstreamTransport;
  /** 仅 overseas_doh 生效：绑定本地代理端口（如 127.0.0.1:7890） */
  proxy?: string | null;
  /** 该上游的请求超时（毫秒） */
  timeoutMs: number;
  enabled: boolean;
  /** 权重，用于负载均衡 */
  weight: number;
}

/** 上游池：三层池化管理的核心结构 */
export interface UpstreamPool {
  id: PoolId;
  /** 展示名称 */
  label: string;
  /** 描述，用于界面说明 */
  description: string;
  /** 池内上游列表 */
  upstreams: Upstream[];
  /** 并发查询数量上限（防抢答/降低延迟） */
  concurrent: number;
  /** 是否优先伪造应答（本地/国内池通常为 true） */
  enabled: boolean;
}

/** 一条路由规则 */
export interface RouteRule {
  id: string;
  /** 规则表达式，如 geosite:cn、domain:example.com、keyword:xxx */
  expr: string;
  /** 命中的目标池 */
  targetPool: PoolId;
  /** 规则说明 */
  note?: string;
  enabled: boolean;
}

/** 防泄漏策略开关 */
export interface LeakProtection {
  /** 禁止非加密上游作为最终解析（防 DNS 泄漏） */
  blockPlainDns: boolean;
  /** 开启防抢答：丢弃未匹配到规则的应答 */
  antiHijack: boolean;
  /** 丢弃来自非预期上游的应答 */
  strictResponseSource: boolean;
  /** 对命中海外规则的域名强制走加密通道 */
  forceEncryptedOverseas: boolean;
  /** 跨境加密池使用的本地代理隧道（如 socks5://127.0.0.1:6153）；配置后海外查询全部走隧道 */
  proxyUrl?: string | null;
  /** 是否对海外域名屏蔽 AAAA 记录（减少 IPv6 直连泄漏） */
  blockAaaaForOverseas: boolean;
  /** 是否屏蔽 HTTPS/SVCB（TYPE65），避免客户端绕过本地解析 */
  blockHttpsRecord: boolean;
  /** 附加的国内直连域名（domain-suffix 匹配） */
  domesticDomains: string[];
  /** 是否启用 GeoSite 规则集（`runtime/rules/geosite_cn.txt` 等）参与分流 */
  useGeositeRules: boolean;
  /** 规则集下载镜像前缀（如 `https://ghproxy.net/`）；留空则直连上游源 */
  rulesetMirror?: string | null;
}

/** 引擎无关的完整 DNS 配置模型 */
export interface DnsConfig {
  version: number;
  /** 本地监听地址，默认 127.0.0.1:5335（规避 mDNS 对 5353 的占用） */
  listen: string;
  /** 统计/API 端口，默认 9091 */
  apiPort: number;
  pools: UpstreamPool[];
  rules: RouteRule[];
  leakProtection: LeakProtection;
  /** 日志级别 */
  logLevel: 'error' | 'warn' | 'info' | 'debug';
  /** 应用启动时是否自动拉起 DNS 服务（v0.2.0 新增，默认 false） */
  autoStartDns: boolean;
}

/** 环境探测结果（commands/health.rs 的返回） */
export interface HealthReport {
  appVersion: string;
  platform: string;
  /** sidecar 可执行文件路径 */
  sidecarPath: string;
  /** sidecar 可执行文件是否存在 */
  sidecarPresent: boolean;
  /** sidecar 版本号（可执行文件存在且能 --version 时） */
  sidecarVersion: string | null;
  /** sidecar 是否正在监听 */
  sidecarReady: boolean;
  /** 监听地址 */
  listen: string;
  /** 监听端口是否被占用 */
  listenPortInUse: boolean;
  /** 配置存储目录 */
  configDir: string;
  /** 探测过程的问题列表 */
  issues: string[];
}

/** Sidecar 运行状态 */
export type ServiceState = 'stopped' | 'starting' | 'running' | 'error' | 'crashed';

/** 服务状态快照（commands/service.rs 返回） */
export interface ServiceStatus {
  state: ServiceState;
  pid: number | null;
  uptimeSecs: number;
  lastError: string | null;
  restartCount: number;
  /** 当前生效的监听地址 */
  listen: string;
  /** 当前生效的 API 端口 */
  apiPort: number;
  /** 生成的 mosdns.yaml 路径 */
  configPath: string;
}

/** 配置校验结果 */
export interface ValidateResult {
  ok: boolean;
  errors: string[];
}

/* ---------------- Phase 3：导出 / 日志 / 自检 ---------------- */

/** 客户端配置导出目标 */
export type ExportTarget = 'surge' | 'clash' | 'openwrt';

/** 一次导出的结果 */
export interface ExportResult {
  target: ExportTarget;
  /** 建议的文件名（含扩展名） */
  fileName: string;
  /** 一行说明 */
  summary: string;
  /** 生成的内容 */
  content: string;
}

/** 一条 mosdns 日志 */
export interface LogEntry {
  raw: string;
  /** INFO / WARN / ERROR / DEBUG / OTHER */
  level: string;
  /** 时间戳（解析不出来时为空串） */
  timestamp: string;
}

/** 单项探针结果 */
export interface ProbeResult {
  name: string;
  qname: string;
  /** A / AAAA / HTTPS */
  qtype: string;
  ok: boolean;
  /** NOERROR / NXDOMAIN / SERVFAIL / TIMEOUT … */
  rcode: string;
  answerCount: number;
  latencyMs: number | null;
  answers: string[];
  detail: string | null;
}

/** 防泄漏自检报告 */
export interface SelfTestReport {
  address: string;
  probes: ProbeResult[];
  passed: number;
  total: number;
  summary: string;
  advice: string[];
}

/** 自检可选入参 */
export interface SelfTestOptions {
  connectivityDomain?: string;
  domesticDomain?: string;
  overseasDomain?: string;
  strategyDomain?: string;
}


/** 默认配置的工厂：与 Rust 侧 DnsConfig::default() 保持一致 */
export function createDefaultConfig(): DnsConfig {
  return {
    version: 1,
    listen: '127.0.0.1:5335',
    apiPort: 9091,
    pools: [
      {
        id: 'local_isp',
        label: '本地 / 运营商 DNS',
        description: '系统默认 DNS 与运营商 DNS，用于局域网与直连域名',
        upstreams: [
          {
            id: 'isp_main',
            name: '运营商 DNS',
            address: '223.5.5.5:53',
            transport: 'udp',
            proxy: null,
            timeoutMs: 3000,
            enabled: true,
            weight: 1,
          },
        ],
        concurrent: 1,
        enabled: true,
      },
      {
        id: 'domestic_doh',
        label: '国内 DoH',
        description: '国内公共 DoH，规避运营商劫持',
        upstreams: [
          {
            id: 'dnspod_doh',
            name: 'DNSPod DoH',
            address: 'https://doh.pub/dns-query',
            transport: 'doh',
            proxy: null,
            timeoutMs: 3000,
            enabled: true,
            weight: 1,
          },
          {
            id: 'alidns_doh',
            name: '阿里 DoH',
            address: 'https://dns.alidns.com/dns-query',
            transport: 'doh',
            proxy: null,
            timeoutMs: 3000,
            enabled: true,
            weight: 1,
          },
        ],
        concurrent: 2,
        enabled: true,
      },
      {
        id: 'overseas_doh',
        label: '跨境加密 DoH / DoT',
        description: '跨境加密上游，通过本地代理隧道出网，绝不直连',
        upstreams: [
          {
            id: 'cloudflare_doh',
            name: 'Cloudflare DoH',
            address: 'https://1.1.1.1/dns-query',
            transport: 'doh',
            proxy: 'socks5://127.0.0.1:6153',
            timeoutMs: 3000,
            enabled: true,
            weight: 1,
          },
          {
            id: 'google_doh',
            name: 'Google DoH',
            address: 'https://dns.google/dns-query',
            transport: 'doh',
            proxy: 'socks5://127.0.0.1:6153',
            timeoutMs: 3000,
            enabled: true,
            weight: 1,
          },
        ],
        concurrent: 2,
        enabled: true,
      },
    ],
    rules: [
      {
        id: 'rule_cn',
        expr: 'geosite:cn',
        targetPool: 'domestic_doh',
        note: '国内域名走国内 DoH',
        enabled: true,
      },
      {
        id: 'rule_local',
        expr: 'domain-suffix:local',
        targetPool: 'local_isp',
        note: '本地域名走运营商 DNS',
        enabled: true,
      },
      {
        id: 'rule_overseas',
        expr: 'geosite:geolocation-!cn',
        targetPool: 'overseas_doh',
        note: '境外域名走跨境加密 DoH',
        enabled: true,
      },
    ],
    leakProtection: {
      blockPlainDns: true,
      antiHijack: true,
      strictResponseSource: true,
      forceEncryptedOverseas: true,
      proxyUrl: 'socks5://127.0.0.1:6153',
      blockAaaaForOverseas: false,
      blockHttpsRecord: false,
      domesticDomains: [],
      useGeositeRules: false,
      rulesetMirror: null,
    },
    logLevel: 'info',
    autoStartDns: false,
  };
}

/* ---------------- v0.2.0：配置备份 ---------------- */

/** 配置备份文件的包裹结构（`export_config_json` 的导出格式） */
export interface ConfigBackupPayload {
  /** 备份格式标识，固定为 `dnsloom.config.v1` */
  schema: string;
  /** 导出时间（RFC3339，UTC） */
  exported_at: string;
  /** 导出时的应用版本 */
  app_version: string;
  /** 完整 DNS 配置 */
  config: DnsConfig;
}

/** 导入结果：导入并生效后的完整配置 */
export interface ImportResult {
  config: DnsConfig;
}

/* ---------------- v0.2.0：GeoSite 规则集 ---------------- */

/** 单个规则集文件的状态 */
export interface RulesetFileInfo {
  name: string;
  label: string;
  exists: boolean;
  /** 有效条目数（非空且非注释行） */
  lineCount: number;
  sizeBytes: number;
  /** 最近更新时间（RFC3339，UTC）；未下载时为 null */
  updatedAt: string | null;
}

/** 规则集整体状态（`get_ruleset_status` 返回） */
export interface RulesetStatus {
  rulesDir: string;
  files: RulesetFileInfo[];
  /** `geosite_cn.txt` 是否已就绪 */
  ready: boolean;
}



