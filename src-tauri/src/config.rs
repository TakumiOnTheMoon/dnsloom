//! 跨平台路径解析与全局常量。

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// DnsLoom 本地 DNS 监听地址：绝不占用系统 53 端口，避免破坏 Surge Fake-IP 与代理分流。
/// 默认使用 5335：5353 在 macOS（mDNSResponder）与 Windows（svchost mDNS）上会被占用。
pub const LISTEN_HOST: &str = "127.0.0.1";
pub const LISTEN_PORT: u16 = 5335;
/// 组合监听地址，用于 MosDNS 配置与探测
pub const LISTEN_ADDR: &str = "127.0.0.1:5335";

/// 历史上被 mDNS 占用的端口，用于给出明确提示
pub const MDNS_PORT: u16 = 5353;

/// MosDNS 统计 / API 端口
pub const API_PORT: u16 = 9091;

/// Sidecar 可执行文件名（不含平台后缀，Tauri externalBin 会自动补齐）
pub const SIDECAR_BASE_NAME: &str = "mosdns";

/// 配置文件名称
pub const CONFIG_FILE_NAME: &str = "dnsloom.config.json";

/// 应用运行期需要使用的目录
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
}

/// 配置目录下与运行时相关的路径
impl AppPaths {
    /// 完整配置文件路径
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join(CONFIG_FILE_NAME)
    }

    /// 运行时目录（放生成的 mosdns.yaml）
    pub fn runtime_dir(&self) -> PathBuf {
        self.config_dir.join("runtime")
    }

    /// 生成的 mosdns.yaml 路径
    pub fn mosdns_yaml(&self) -> PathBuf {
        self.runtime_dir().join("mosdns.yaml")
    }

    /// 日志目录
    pub fn logs_dir(&self) -> PathBuf {
        self.config_dir.join("logs")
    }

    /// mosdns 日志文件
    pub fn mosdns_log(&self) -> PathBuf {
        self.logs_dir().join("mosdns.log")
    }
}

/// 跨平台配置目录：macOS 使用 Application Support，Windows 使用 Roaming AppData。
pub fn config_dir(app: &AppHandle) -> Result<PathBuf, tauri::Error> {
    app.path().app_config_dir()
}

/// GeoSite 规则集目录：`app_data_dir()/runtime/rules`
///
/// 说明：macOS 与 Windows 上 `app_config_dir` 与 `app_data_dir` 指向同一目录，
/// 因此该目录与 `mosdns.yaml` 所在的 `runtime/` 同级。
pub fn rules_dir(app: &AppHandle) -> Result<PathBuf, tauri::Error> {
    Ok(app.path().app_data_dir()?.join("runtime").join("rules"))
}

/// 把 `SystemTime` 格式化为 RFC3339（UTC，如 `2026-12-31T08:20:00Z`）。
/// 自实现以避免引入 chrono 依赖。
pub fn rfc3339(time: std::time::SystemTime) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let secs = time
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

/// 当前时间的 RFC3339 文本。
pub fn rfc3339_now() -> String {
    rfc3339(std::time::SystemTime::now())
}

/// 返回当前平台标识，用于环境探测结果展示。
pub fn platform_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Unknown"
    }
}

/// 解析 sidecar 可执行文件路径。
/// 优先使用 Tauri 官方 `resolve_external_bin`（同时覆盖打包后的布局）；
/// 开发期（未打包）则回退到 `src-tauri/binaries/` 下按 target triple 命名的文件。
pub fn sidecar_path(app: &AppHandle) -> Option<PathBuf> {
    // 1) 官方解析：打包后 sidecar 与主程序同目录
    if let Ok(p) = app.path().resolve_external_bin(SIDECAR_BASE_NAME) {
        if p.exists() {
            return Some(p);
        }
    }

    // 2) 开发期回退：src-tauri/binaries/<name>-<target-triple><suffix>
    let exe_suffix = std::env::consts::EXE_SUFFIX;
    let binaries = if let Ok(exe) = std::env::current_exe() {
        exe.parent().map(|d| d.join("binaries"))
    } else {
        None
    }
    .or_else(|| {
        // 开发时 current_exe 位于 target/debug/dnsloom.exe，需上溯到 src-tauri/binaries
        let exe = std::env::current_exe().ok()?;
        let mut dir = exe.parent()?;
        for _ in 0..4 {
            let candidate = dir.join("binaries");
            if candidate.is_dir() {
                return Some(candidate);
            }
            dir = dir.parent()?;
        }
        None
    });

    if let Some(binaries) = binaries {
        if let Ok(entries) = std::fs::read_dir(&binaries) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(SIDECAR_BASE_NAME) && name.ends_with(exe_suffix) {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

