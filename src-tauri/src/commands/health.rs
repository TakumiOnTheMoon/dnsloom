//! Phase 1：环境探测与 Sidecar 就绪检查，以及配置读写命令。

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::config::{self, AppPaths};
use crate::models::DnsConfig;

/// 环境探测结果（字段与前端 HealthReport 一一对应）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    pub app_version: String,
    pub platform: String,
    pub sidecar_path: String,
    pub sidecar_present: bool,
    pub sidecar_version: Option<String>,
    pub sidecar_ready: bool,
    pub listen: String,
    pub listen_port_in_use: bool,
    pub config_dir: String,
    pub issues: Vec<String>,
}

/// 检查 TCP 端口是否已被占用（先用它判断 5353 是否有人监听）。
fn is_port_in_use(host: &str, port: u16) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    let addr = format!("{host}:{port}");
    match addr.to_socket_addrs() {
        Ok(mut addrs) => match addrs.next() {
            Some(sock) => TcpStream::connect_timeout(&sock, Duration::from_millis(300)).is_ok(),
            None => false,
        },
        Err(_) => false,
    }
}

/// 读取 sidecar 版本号：mosdns 5.x 使用 `version` 子命令输出，失败则返回 None。
fn read_sidecar_version(path: &std::path::Path) -> Option<String> {
    let output = std::process::Command::new(path).arg("version").output().ok()?;
    let text = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).trim().to_string()
    };
    if text.is_empty() {
        None
    } else {
        Some(text.lines().next().unwrap_or_default().trim().to_string())
    }
}

/// Phase 1 环境探测 + Sidecar 就绪检查（与 supervisor 运行状态联动）。
#[tauri::command]
pub async fn check_health(
    paths: State<'_, AppPaths>,
    supervisor: State<'_, crate::core::supervisor::Supervisor>,
    app: AppHandle,
) -> Result<HealthReport, String> {
    let mut issues: Vec<String> = Vec::new();

    // 与 supervisor 的当前配置保持一致（用户可在防泄漏策略里改端口）
    let (listen, listen_host, listen_port) = {
        let cfg = supervisor.inner().get_config().await;
        let (host, port) = cfg.listen_host_port();
        (cfg.listen.clone(), host, port)
    };
    let listen_port_in_use = is_port_in_use(&listen_host, listen_port);

    let sidecar = config::sidecar_path(&app);
    let sidecar_path = sidecar
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(未找到 mosdns sidecar)".to_string());
    let sidecar_present = sidecar.is_some();
    let sidecar_version = sidecar.as_ref().and_then(|p| read_sidecar_version(p));

    if !sidecar_present {
        issues.push(
            "未找到 mosdns sidecar，请先执行 scripts/fetch_mosdns.ps1（Windows）或 scripts/fetch_mosdns.sh（macOS）。"
                .to_string(),
        );
    }

    // 端口被占用时的归因分析
    let listener_is_sidecar = listen_port_in_use && is_sidecar_listening(sidecar.as_deref(), listen_port);
    let sidecar_ready = sidecar_present && listener_is_sidecar;

    if listen_port_in_use && !listener_is_sidecar {
        if listen_port == config::MDNS_PORT {
            issues.push(format!(
                "检测到系统 mDNS 占用（端口 {listen_port}），建议改用 {} 端口。",
                config::LISTEN_PORT
            ));
        } else {
            issues.push(format!(
                "端口 {listen_port} 已被其它进程占用，mosdns 无法绑定该端口。"
            ));
        }
    }

    if sidecar_present && !sidecar_ready {
        issues.push("mosdns sidecar 已就绪但当前未运行。".to_string());
    }

    Ok(HealthReport {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: config::platform_name().to_string(),
        sidecar_path,
        sidecar_present,
        sidecar_version,
        sidecar_ready,
        listen,
        listen_port_in_use,
        config_dir: paths.config_dir.display().to_string(),
        issues,
    })
}

/// 判断指定 UDP 端口的监听进程是否为 mosdns sidecar。
/// 通过系统命令查询端口所属进程名；查询失败时保守返回 true。
fn is_sidecar_listening(sidecar: Option<&std::path::Path>, port: u16) -> bool {
    let Some(sidecar) = sidecar else {
        return false;
    };
    let expected = sidecar
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    // Windows: netstat -ano + tasklist；macOS/Linux: lsof
    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("netstat")
            .args(["-ano", "-p", "UDP"])
            .output();
        let Ok(output) = output else { return true };
        let text = String::from_utf8_lossy(&output.stdout);
        let port_token = format!(":{port}");
        let Some(line) = text.lines().find(|l| l.contains(&port_token)) else {
            return false;
        };
        let Some(pid) = line.split_whitespace().last() else {
            return true;
        };
        let task = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output();
        let Ok(task) = task else { return true };
        let name = String::from_utf8_lossy(&task.stdout).to_lowercase();
        name.contains(&expected) || name.contains(crate::config::SIDECAR_BASE_NAME)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let output = std::process::Command::new("lsof")
            .args(["-nP", &format!("-i:{port}")])
            .output();
        let Ok(output) = output else { return true };
        String::from_utf8_lossy(&output.stdout).to_lowercase().contains(&expected)
    }
}

/// 读取持久化的 DNS 配置；文件不存在时返回默认配置。
#[tauri::command]
pub fn load_dns_config(paths: State<'_, AppPaths>) -> Result<DnsConfig, String> {
    let file = paths.config_file();
    if !file.exists() {
        return Ok(DnsConfig::default());
    }
    let raw = std::fs::read_to_string(&file)
        .map_err(|e| format!("读取配置失败 {}: {e}", file.display()))?;
    serde_json::from_str::<DnsConfig>(&raw).map_err(|e| format!("解析配置失败: {e}"))
}

/// 保存 DNS 配置到磁盘（写入前会做一次反序列化校验）。
#[tauri::command]
pub fn save_dns_config(paths: State<'_, AppPaths>, config: DnsConfig) -> Result<(), String> {
    let file = paths.config_file();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&config).map_err(|e| format!("序列化配置失败: {e}"))?;
    std::fs::write(&file, json).map_err(|e| format!("写入配置失败 {}: {e}", file.display()))?;
    Ok(())
}
