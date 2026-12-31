//! 系统集成命令：跨平台打开数据目录 / 日志目录。

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// 允许传入的子目录白名单（防路径穿越）
const ALLOWED_SUBDIRS: [&str; 2] = ["logs", "runtime"];

/// 跨平台打开数据目录：默认 `app_data_dir()`，可传 `logs` 或 `runtime`。
///
/// - macOS：`open <path>`
/// - Windows：`explorer <path>`
/// - Linux：`xdg-open <path>`
#[tauri::command]
pub fn open_runtime_dir(app: AppHandle, subdir: Option<String>) -> Result<String, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("无法确定数据目录: {e}"))?;

    let mut target: PathBuf = base;
    if let Some(sub) = subdir {
        let sub = sub.trim();
        if !sub.is_empty() {
            if !ALLOWED_SUBDIRS.contains(&sub) {
                return Err(format!(
                    "不支持的子目录「{sub}」，仅允许 {}",
                    ALLOWED_SUBDIRS.join(" / ")
                ));
            }
            target = target.join(sub);
        }
    }

    std::fs::create_dir_all(&target)
        .map_err(|e| format!("创建目录失败 {}: {e}", target.display()))?;

    let path_str = target.display().to_string();

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法打开目录（open）: {e}"))?;
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法打开目录（explorer）: {e}"))?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法打开目录（xdg-open）: {e}"))?;
    }

    Ok(path_str)
}
