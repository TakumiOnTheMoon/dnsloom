//! 核心引擎：YAML 生成、Sidecar 托管、客户端配置导出、DNS 探针与 GeoSite 规则集。

pub mod exporters;
pub mod mosdns_gen;
pub mod probe;
pub mod ruleset;
pub mod supervisor;

use crate::models::ServiceStatus;

/// 托盘状态行文本（供 supervisor 在状态变化时刷新菜单项）
pub fn tray_status_text(status: &ServiceStatus) -> String {
    match status.state {
        crate::models::ServiceState::Running => {
            format!("状态：运行中 ({})", status.listen)
        }
        crate::models::ServiceState::Starting => "状态：启动中…".to_string(),
        crate::models::ServiceState::Error => "状态：错误".to_string(),
        crate::models::ServiceState::Crashed => "状态：已崩溃".to_string(),
        crate::models::ServiceState::Stopped => "状态：已停止".to_string(),
    }
}

/// 托盘 Tooltip 文本（随服务状态变化）
pub fn tray_tooltip_text(status: &ServiceStatus) -> String {
    match status.state {
        crate::models::ServiceState::Running => match status.pid {
            Some(pid) => format!("DnsLoom — 运行中 ({} | PID {pid})", status.listen),
            None => format!("DnsLoom — 运行中 ({})", status.listen),
        },
        crate::models::ServiceState::Starting => "DnsLoom — 启动中...".to_string(),
        crate::models::ServiceState::Error => "DnsLoom — 错误（请打开主窗口查看）".to_string(),
        crate::models::ServiceState::Crashed => "DnsLoom — 已崩溃（请打开主窗口查看）".to_string(),
        crate::models::ServiceState::Stopped => "DnsLoom — 已停止".to_string(),
    }
}

/// 托盘「启动 / 停止」菜单项文案（随服务状态变化）
pub fn tray_toggle_text(status: &ServiceStatus) -> &'static str {
    match status.state {
        crate::models::ServiceState::Running | crate::models::ServiceState::Starting => "停止服务",
        _ => "启动服务",
    }
}

