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

