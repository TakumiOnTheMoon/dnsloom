//! GeoSite 规则集管理命令：状态查询 / 下载更新 / 清空缓存。

use tauri::{AppHandle, State};

use crate::config::{self, AppPaths};
use crate::core::mosdns_gen;
use crate::core::ruleset::{self, RulesetStatus};
use crate::core::supervisor::Supervisor;
use crate::models::ServiceState;

/// 读取规则集当前状态（不发起任何网络请求）。
#[tauri::command]
pub fn get_ruleset_status(app: AppHandle) -> Result<RulesetStatus, String> {
    let dir = config::rules_dir(&app).map_err(|e| format!("无法确定规则集目录: {e}"))?;
    Ok(ruleset::status(&dir))
}

/// 下载 / 更新规则集。
///
/// `mirror` 为空时回退到配置里的 `ruleset_mirror`。
/// 更新成功后若服务正在运行，会重新渲染 `mosdns.yaml` 并重启使其生效。
#[tauri::command]
pub async fn update_rulesets(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    supervisor: State<'_, Supervisor>,
    mirror: Option<String>,
) -> Result<RulesetStatus, String> {
    let dir = config::rules_dir(&app).map_err(|e| format!("无法确定规则集目录: {e}"))?;

    let cfg_mirror = supervisor
        .inner()
        .get_config()
        .await
        .leak_protection
        .ruleset_mirror;
    let effective = mirror
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .or(cfg_mirror);

    let st = ruleset::update(&dir, effective.as_deref()).await?;
    rerender_and_restart(&app, &paths, &supervisor).await?;
    Ok(st)
}

/// 清空规则集文件（自动回退到手动 `domestic_domains` 列表），必要时重启服务。
#[tauri::command]
pub async fn clear_rulesets(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    supervisor: State<'_, Supervisor>,
) -> Result<RulesetStatus, String> {
    let dir = config::rules_dir(&app).map_err(|e| format!("无法确定规则集目录: {e}"))?;
    let st = ruleset::clear(&dir)?;
    rerender_and_restart(&app, &paths, &supervisor).await?;
    Ok(st)
}

/// 重新渲染 `mosdns.yaml`；若服务正在运行则重启使其生效。
async fn rerender_and_restart(
    app: &AppHandle,
    paths: &AppPaths,
    supervisor: &Supervisor,
) -> Result<(), String> {
    let cfg = supervisor.get_config().await;
    let yaml_path = paths.mosdns_yaml();
    if let Some(parent) = yaml_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 runtime 目录失败: {e}"))?;
    }
    let yaml = mosdns_gen::render_yaml_with_rules(&cfg, config::rules_dir(app).ok().as_deref());
    std::fs::write(&yaml_path, yaml).map_err(|e| format!("写入 mosdns.yaml 失败: {e}"))?;

    let status = supervisor.status().await;
    if matches!(status.state, ServiceState::Running | ServiceState::Starting) {
        supervisor
            .restart(app)
            .await
            .map_err(|e| format!("规则已更新，但重启服务失败: {e}"))?;
    }
    Ok(())
}
