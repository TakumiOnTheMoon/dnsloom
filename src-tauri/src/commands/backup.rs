//! 配置备份命令：导出为 JSON 备份文件、从 JSON 备份导入（带严格校验）。

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::config::AppPaths;
use crate::core::mosdns_gen;
use crate::core::supervisor::Supervisor;
use crate::models::{DnsConfig, ServiceState};

/// 备份文件格式标识
pub const BACKUP_SCHEMA: &str = "dnsloom.config.v1";

/// 导出用的包裹结构（`exported_at` / `app_version` 保持 snake_case，与文档一致）
#[derive(Debug, Serialize)]
struct BackupPayload<'a> {
    schema: &'a str,
    exported_at: String,
    app_version: String,
    config: &'a DnsConfig,
}

/// 把当前 UTC 时间格式化为 RFC3339（如 `2026-12-31T08:20:00Z`），避免引入 chrono 依赖。
fn rfc3339_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;

    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    // 民用历换算（Howard Hinnant 算法）
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }

    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// 导出当前配置为备份 JSON。
///
/// - 传 `target_path`：写入该文件并返回路径；
/// - 不传：直接返回 JSON 文本，供前端下载 / 复制。
#[tauri::command]
pub async fn export_config_json(
    app: AppHandle,
    supervisor: State<'_, Supervisor>,
    target_path: Option<String>,
) -> Result<String, String> {
    let config = supervisor.inner().get_config().await;

    let payload = BackupPayload {
        schema: BACKUP_SCHEMA,
        exported_at: rfc3339_now(),
        app_version: app.package_info().version.to_string(),
        config: &config,
    };
    let json =
        serde_json::to_string_pretty(&payload).map_err(|e| format!("序列化配置失败: {e}"))?;

    match target_path {
        Some(path) => {
            let p = std::path::Path::new(&path);
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
                }
            }
            std::fs::write(p, json.as_bytes()).map_err(|e| format!("写入备份文件失败: {e}"))?;
            Ok(path)
        }
        None => Ok(json),
    }
}

/// 备份文件解析：支持带 `schema` 的包裹格式，也支持裸 `DnsConfig` JSON。
fn parse_backup(raw: &str) -> Result<DnsConfig, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("备份内容不是合法 JSON: {e}"))?;

    // 带 schema 的包裹格式
    if let Some(schema) = value.get("schema").and_then(|v| v.as_str()) {
        if schema != BACKUP_SCHEMA {
            return Err(format!(
                "不支持的备份格式「{schema}」，当前仅支持 {BACKUP_SCHEMA}"
            ));
        }
        let inner = value
            .get("config")
            .ok_or_else(|| "备份文件缺少 config 字段".to_string())?;
        return serde_json::from_value::<DnsConfig>(inner.clone())
            .map_err(|e| format!("解析备份配置失败: {e}"));
    }

    // 裸 DnsConfig
    serde_json::from_value::<DnsConfig>(value).map_err(|e| format!("解析备份配置失败: {e}"))
}

/// 从备份 JSON 导入配置。
///
/// 导入前会强制校验（监听地址、端口合法性、三池至少各有一个启用上游等）；
/// 校验失败直接返回错误，**不会覆盖**现有配置。
/// 校验通过后落盘并重新渲染 `mosdns.yaml`；若 `sync_and_restart` 为真且服务正在运行，则重启服务。
#[tauri::command]
pub async fn import_config_json(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    supervisor: State<'_, Supervisor>,
    raw_json: String,
    sync_and_restart: bool,
) -> Result<DnsConfig, String> {
    let cfg = parse_backup(&raw_json)?;

    // 强制校验：不通过则不落盘、不改内存配置
    let errors = cfg.validate();
    if !errors.is_empty() {
        return Err(format!("配置校验未通过：{}", errors.join(" ")));
    }

    // 1) 落盘结构化配置
    let file = paths.config_file();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    std::fs::write(&file, json).map_err(|e| format!("写入配置失败: {e}"))?;

    // 2) 重新渲染 mosdns.yaml
    let yaml_path = paths.mosdns_yaml();
    if let Some(parent) = yaml_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 runtime 目录失败: {e}"))?;
    }
    let yaml = mosdns_gen::render_yaml(&cfg);
    std::fs::write(&yaml_path, yaml).map_err(|e| format!("写入 mosdns.yaml 失败: {e}"))?;

    // 3) 同步内存配置
    supervisor.inner().set_config(cfg.clone()).await;

    // 4) 按需重启服务
    if sync_and_restart {
        let status = supervisor.inner().status().await;
        if matches!(status.state, ServiceState::Running | ServiceState::Starting) {
            supervisor
                .inner()
                .restart(&app)
                .await
                .map_err(|e| format!("配置已导入，但重启服务失败: {e}"))?;
        }
    }

    Ok(cfg)
}
