//! 配置相关命令：YAML 预览与配置校验。

use serde::Serialize;
use tauri::State;

use crate::core::mosdns_gen;
use crate::models::DnsConfig;

/// 校验结果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateResult {
    pub ok: bool,
    pub errors: Vec<String>,
}

/// 预览生成的 mosdns.yaml（不落盘、不启动服务）。
/// 若配置开启了 GeoSite 规则集且规则文件存在，会一并写入 `domain_set` 插件。
#[tauri::command]
pub fn preview_mosdns_yaml(app: tauri::AppHandle, config: DnsConfig) -> Result<String, String> {
    let rules = crate::config::rules_dir(&app).ok();
    Ok(mosdns_gen::render_yaml_with_rules(&config, rules.as_deref()))
}

/// 校验 DnsConfig：返回 ok + 错误列表。
#[tauri::command]
pub fn validate_dns_config(config: DnsConfig) -> ValidateResult {
    let errors = config.validate();
    ValidateResult {
        ok: errors.is_empty(),
        errors,
    }
}

/// 保存配置到磁盘并同步给 supervisor 的内存配置。
#[tauri::command]
pub async fn save_dns_config_and_sync(
    paths: State<'_, crate::config::AppPaths>,
    supervisor: State<'_, crate::core::supervisor::Supervisor>,
    config: DnsConfig,
) -> Result<ValidateResult, String> {
    let errors = config.validate();
    if !errors.is_empty() {
        return Ok(ValidateResult { ok: false, errors });
    }

    let file = paths.config_file();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&config).map_err(|e| format!("序列化配置失败: {e}"))?;
    std::fs::write(&file, json).map_err(|e| format!("写入配置失败: {e}"))?;

    supervisor.set_config(config).await;
    Ok(ValidateResult {
        ok: true,
        errors: Vec::new(),
    })
}
