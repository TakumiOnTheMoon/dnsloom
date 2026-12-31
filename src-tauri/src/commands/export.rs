//! 客户端对接配置导出命令。

use tauri::State;

use crate::core::exporters::{self, ExportResult, ExportTarget};
use crate::core::supervisor::Supervisor;

/// 导出指定目标的客户端配置（基于 supervisor 当前生效的配置）
#[tauri::command]
pub async fn export_client_config(
    supervisor: State<'_, Supervisor>,
    target: ExportTarget,
) -> Result<ExportResult, String> {
    let cfg = supervisor.inner().get_config().await;
    Ok(exporters::export(&cfg, target))
}

/// 把导出内容保存到指定路径（由前端通过文件对话框选好路径后传入）
#[tauri::command]
pub fn save_export_file(path: String, content: String) -> Result<usize, String> {
    let p = std::path::Path::new(&path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
    }
    std::fs::write(p, content.as_bytes()).map_err(|e| format!("写入导出文件失败: {e}"))?;
    Ok(content.len())
}
