/**
 * Tauri invoke() 命令封装。
 * 所有与 Rust 后端的交互都经过这里，组件不直接 import @tauri-apps/api。
 */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  DnsConfig,
  ExportResult,
  ExportTarget,
  HealthReport,
  ImportResult,
  LogEntry,
  RulesetStatus,
  SelfTestOptions,
  SelfTestReport,
  ServiceStatus,
  ValidateResult,
} from '@/types/dns';

/** 判断当前是否运行在 Tauri 容器内（浏览器预览时为 false） */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/* ---------------- Phase 1 ---------------- */

/** 环境探测 + Sidecar 就绪检查（与 supervisor 状态联动） */
export async function checkHealth(): Promise<HealthReport> {
  return invoke<HealthReport>('check_health');
}

/** 读取当前持久化的 DNS 配置（不存在时后端返回默认配置） */
export async function loadDnsConfig(): Promise<DnsConfig> {
  return invoke<DnsConfig>('load_dns_config');
}

/** 保存 DNS 配置到磁盘 */
export async function saveDnsConfig(config: DnsConfig): Promise<void> {
  return invoke<void>('save_dns_config', { config });
}

/* ---------------- Phase 2：配置引擎 ---------------- */

/** 预览生成的 mosdns.yaml（不落盘、不启动服务） */
export async function previewMosdnsYaml(config: DnsConfig): Promise<string> {
  return invoke<string>('preview_mosdns_yaml', { config });
}

/** 校验 DnsConfig，返回 ok 与错误列表 */
export async function validateDnsConfig(config: DnsConfig): Promise<ValidateResult> {
  return invoke<ValidateResult>('validate_dns_config', { config });
}

/** 保存配置并同步给 supervisor 内存（校验不通过时返回 ok:false） */
export async function saveDnsConfigAndSync(config: DnsConfig): Promise<ValidateResult> {
  return invoke<ValidateResult>('save_dns_config_and_sync', { config });
}

/* ---------------- Phase 2：服务控制 ---------------- */

export async function startDns(): Promise<ServiceStatus> {
  return invoke<ServiceStatus>('start_dns');
}

export async function stopDns(): Promise<ServiceStatus> {
  return invoke<ServiceStatus>('stop_dns');
}

export async function restartDns(): Promise<ServiceStatus> {
  return invoke<ServiceStatus>('restart_dns');
}

export async function getServiceStatus(): Promise<ServiceStatus> {
  return invoke<ServiceStatus>('get_service_status');
}

/** 订阅后端服务状态广播事件，返回取消订阅函数 */
export async function onServiceStatus(
  handler: (status: ServiceStatus) => void,
): Promise<() => void> {
  return listen<ServiceStatus>('dnsloom://service-status', (event) => {
    handler(event.payload);
  });
}

/* ---------------- Phase 3：导出 / 日志 / 自检 ---------------- */

/** 导出指定目标（surge / clash / openwrt）的客户端配置 */
export async function exportClientConfig(target: ExportTarget): Promise<ExportResult> {
  return invoke<ExportResult>('export_client_config', { target });
}

/** 把导出内容写到指定路径（路径由前端选好后传入），返回写入字节数 */
export async function saveExportFile(path: string, content: string): Promise<number> {
  return invoke<number>('save_export_file', { path, content });
}

/** 读取 mosdns 日志（默认 200 条），可按级别 / 关键字过滤 */
export async function readMosdnsLogs(
  limit?: number,
  levelFilter?: string | null,
  keyword?: string | null,
): Promise<LogEntry[]> {
  return invoke<LogEntry[]>('read_mosdns_logs', {
    limit: limit ?? 200,
    levelFilter: levelFilter || null,
    keyword: keyword || null,
  });
}

/** 清空 mosdns 日志 */
export async function clearMosdnsLogs(): Promise<void> {
  return invoke<void>('clear_mosdns_logs');
}

/** 执行 4 项 DNS 防泄漏自检 */
export async function runDnsSelfTest(options?: SelfTestOptions): Promise<SelfTestReport> {
  return invoke<SelfTestReport>('run_dns_self_test', { options: options ?? null });
}

/** 打开数据目录（默认 app_data_dir；可传 'logs' 或 'runtime'），返回最终路径 */
export async function openRuntimeDir(subdir?: 'logs' | 'runtime'): Promise<string> {
  return invoke<string>('open_runtime_dir', { subdir: subdir ?? null });
}

/* ---------------- v0.2.0：开机自启 / 配置备份 ---------------- */

/** 读取「开机自启动」当前是否开启 */
export async function getAutostartEnabled(): Promise<boolean> {
  return invoke<boolean>('get_autostart_enabled');
}

/** 开启 / 关闭「开机自启动」，返回操作后的最新状态 */
export async function setAutostartEnabled(enabled: boolean): Promise<boolean> {
  return invoke<boolean>('set_autostart_enabled', { enabled });
}

/**
 * 导出当前配置为备份 JSON。
 * 不传 `targetPath` 时返回 JSON 文本（供前端下载 / 复制）；传入时写入该文件并返回路径。
 */
export async function exportConfigJson(targetPath?: string | null): Promise<string> {
  return invoke<string>('export_config_json', { targetPath: targetPath || null });
}

/**
 * 从备份 JSON 导入配置（后端强制校验，校验失败会抛错且不会覆盖现有配置）。
 * 默认在服务运行时自动重启使其生效。
 */
export async function importConfigJson(
  rawJson: string,
  syncAndRestart = true,
): Promise<ImportResult> {
  const config = await invoke<DnsConfig>('import_config_json', {
    rawJson,
    syncAndRestart,
  });
  return { config };
}

/* ---------------- v0.2.0：GeoSite 规则集 ---------------- */

/** 读取规则集当前状态（不发起任何网络请求） */
export async function getRulesetStatus(): Promise<RulesetStatus> {
  return invoke<RulesetStatus>('get_ruleset_status');
}

/**
 * 下载 / 更新 GeoSite 规则集。
 * `mirror` 留空时后端回退到配置里的 `rulesetMirror`。
 */
export async function updateRulesets(mirror?: string | null): Promise<RulesetStatus> {
  return invoke<RulesetStatus>('update_rulesets', { mirror: mirror || null });
}

/** 清空规则集缓存（自动回退到手动 domesticDomains 列表） */
export async function clearRulesets(): Promise<RulesetStatus> {
  return invoke<RulesetStatus>('clear_rulesets');
}





