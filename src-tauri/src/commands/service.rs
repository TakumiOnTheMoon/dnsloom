//! 服务控制命令：启动 / 停止 / 重启 / 状态查询。

use tauri::{AppHandle, State};

use crate::core::supervisor::Supervisor;
use crate::models::ServiceStatus;

/// 启动 DNS 服务（写 yaml 并拉起 mosdns sidecar）
#[tauri::command]
pub async fn start_dns(app: AppHandle, supervisor: State<'_, Supervisor>) -> Result<ServiceStatus, String> {
    supervisor.inner().start(&app).await
}

/// 停止 DNS 服务
#[tauri::command]
pub async fn stop_dns(
    app: AppHandle,
    supervisor: State<'_, Supervisor>,
) -> Result<ServiceStatus, String> {
    supervisor.inner().stop(Some(&app)).await
}

/// 重启 DNS 服务
#[tauri::command]
pub async fn restart_dns(
    app: AppHandle,
    supervisor: State<'_, Supervisor>,
) -> Result<ServiceStatus, String> {
    supervisor.inner().restart(&app).await
}

/// 查询当前服务状态
#[tauri::command]
pub async fn get_service_status(supervisor: State<'_, Supervisor>) -> Result<ServiceStatus, String> {
    Ok(supervisor.inner().status().await)
}
