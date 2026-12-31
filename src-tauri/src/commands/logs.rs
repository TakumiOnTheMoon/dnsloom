//! MosDNS 日志读取与清空命令。

use serde::Serialize;
use tauri::{AppHandle, Manager};

/// 一条日志（给前端结构化展示）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    /// 原始行文本
    pub raw: String,
    /// 级别：INFO / WARN / ERROR / DEBUG / OTHER
    pub level: String,
    /// 时间戳（如 2026-12-31T14:32:54.251+0800），解析不出来时为空
    pub timestamp: String,
}

/// 解析 mosdns 日志行：`2026-12-31T14:32:54.251+0800\tINFO\tmain\tmsg {...}`
fn parse_line(line: &str) -> LogEntry {
    let raw = line.trim_end_matches(['\r', '\n']).to_string();
    let mut parts = raw.split('\t');

    let timestamp = parts.next().unwrap_or_default().trim().to_string();
    let level_raw = parts.next().unwrap_or_default().trim().to_uppercase();

    let level = match level_raw.as_str() {
        "INFO" => "INFO",
        "WARN" | "WARNING" => "WARN",
        "ERROR" | "ERR" | "FATAL" => "ERROR",
        "DEBUG" => "DEBUG",
        _ => "OTHER",
    }
    .to_string();

    // 时间戳不像时间戳时（例如普通文本行）置空，避免误判
    let timestamp = if timestamp.starts_with("20") { timestamp } else { String::new() };

    LogEntry {
        raw,
        level,
        timestamp,
    }
}

/// 读取日志文件路径（与 supervisor 的日志路径保持一致）
fn log_file(app: &AppHandle) -> std::path::PathBuf {
    if let Ok(dir) = app.path().app_data_dir() {
        return dir.join("logs").join("mosdns.log");
    }
    std::env::temp_dir().join("mosdns.log")
}

/// 读取 mosdns 日志尾部若干行，可按级别/关键字过滤。
#[tauri::command]
pub fn read_mosdns_logs(
    app: AppHandle,
    limit: Option<usize>,
    level_filter: Option<String>,
    keyword: Option<String>,
) -> Result<Vec<LogEntry>, String> {
    let limit = limit.unwrap_or(200).clamp(1, 5000);
    let path = log_file(&app);

    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("读取日志失败 {}: {e}", path.display()))?;

    let level_filter = level_filter
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty() && s != "ALL");
    let keyword = keyword
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let mut entries: Vec<LogEntry> = text
        .lines()
        .rev()
        .take(limit * 3) // 先取多一点，过滤后不足再放宽；这里简单起见取 3 倍窗口
        .map(parse_line)
        .filter(|e| {
            if let Some(lf) = &level_filter {
                if &e.level != lf {
                    return false;
                }
            }
            if let Some(kw) = &keyword {
                if !e.raw.to_lowercase().contains(kw) {
                    return false;
                }
            }
            true
        })
        .collect();

    // 只保留最新的 limit 条，并恢复时间顺序（旧 → 新）
    entries.truncate(limit);
    entries.reverse();
    Ok(entries)
}

/// 清空 mosdns 日志文件（文件不存在时也返回成功）
#[tauri::command]
pub fn clear_mosdns_logs(app: AppHandle) -> Result<(), String> {
    let path = log_file(&app);
    if !path.exists() {
        return Ok(());
    }
    std::fs::write(&path, b"").map_err(|e| format!("清空日志失败 {}: {e}", path.display()))?;
    Ok(())
}
