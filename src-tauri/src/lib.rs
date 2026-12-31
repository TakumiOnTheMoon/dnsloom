//! DnsLoom 应用装配：状态注册、插件挂载、托盘与命令注册。

pub mod commands;
pub mod config;
pub mod core;
pub mod models;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};

/// 托盘图标 ID
pub const TRAY_ID: &str = "dnsloom-tray";

/// 托盘菜单项的固定 ID
const MENU_STATUS: &str = "dnsloom://menu/status";
const MENU_SHOW: &str = "dnsloom://menu/show";
const MENU_TOGGLE: &str = "dnsloom://menu/toggle";
const MENU_RESTART: &str = "dnsloom://menu/restart";
const MENU_QUIT: &str = "dnsloom://menu/quit";

/// 托盘状态行 / 启停项 / 图标句柄的持有者（供 supervisor 在状态变化时刷新文案与 Tooltip）
pub struct TrayStatusItem {
    pub item: MenuItem<tauri::Wry>,
    pub toggle: MenuItem<tauri::Wry>,
    pub tray: TrayIcon<tauri::Wry>,
}

/// 应用运行入口，由 main.rs 调用。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .setup(|app| {
            // 配置目录在启动时准备好，后续命令直接使用
            let config_dir = config::config_dir(app.handle())?;
            std::fs::create_dir_all(&config_dir)?;
            // 让全局状态可被命令直接读取
            let paths = config::AppPaths { config_dir };
            let config_file = paths.config_file();

            // Sidecar 监管器：读取磁盘配置并注入初始值（避免在 setup 里 block_on）
            let initial_cfg = std::fs::read_to_string(&config_file)
                .ok()
                .and_then(|raw| serde_json::from_str::<models::DnsConfig>(&raw).ok())
                .unwrap_or_default();
            let auto_start_dns = initial_cfg.auto_start_dns;
            let supervisor = core::supervisor::Supervisor::with_config(paths.clone(), initial_cfg);
            app.manage(paths);
            app.manage(supervisor.clone());

            // 系统托盘
            if let Err(e) = setup_tray(app) {
                eprintln!("[DnsLoom] 托盘初始化失败: {e}");
            }

            // 由开机自启拉起（带 --silent）时：隐藏主窗口，静默驻留托盘
            if std::env::args().any(|a| a == "--silent") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window.hide();
                    }
                });
            }

            // 配置开启 auto_start_dns 时：应用启动后自动拉起 DNS 服务
            if auto_start_dns {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                    let _ = supervisor.start(&handle).await;
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭按钮 → 隐藏到托盘（不杀后台 DNS 服务）
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::health::check_health,
            commands::health::load_dns_config,
            commands::health::save_dns_config,
            commands::config::preview_mosdns_yaml,
            commands::config::validate_dns_config,
            commands::config::save_dns_config_and_sync,
            commands::service::start_dns,
            commands::service::stop_dns,
            commands::service::restart_dns,
            commands::service::get_service_status,
            commands::export::export_client_config,
            commands::export::save_export_file,
            commands::logs::read_mosdns_logs,
            commands::logs::clear_mosdns_logs,
            commands::probe::run_dns_self_test,
            commands::system::open_runtime_dir,
            commands::system::get_autostart_enabled,
            commands::system::set_autostart_enabled,
            commands::backup::export_config_json,
            commands::backup::import_config_json,
            commands::ruleset::get_ruleset_status,
            commands::ruleset::update_rulesets,
            commands::ruleset::clear_rulesets,
        ])
        .build(tauri::generate_context!())
        .expect("DnsLoom 构建失败")
        .run(|app, event| {
            // 应用退出时务必清理 mosdns 子进程（同步路径，避免事件循环里 block_on）
            if let tauri::RunEvent::Exit = event {
                if let Some(supervisor) = app.try_state::<core::supervisor::Supervisor>() {
                    supervisor.inner().stop_blocking();
                }
            }
        });
}

/// 初始化系统托盘：状态行 + 显示主窗口 + 启停 + 重启 + 退出。
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(app, MENU_STATUS, "状态：已停止", false, None::<&str>)?;
    let show_item = MenuItem::with_id(app, MENU_SHOW, "显示主窗口", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(app, MENU_TOGGLE, "启动服务", true, None::<&str>)?;
    let restart_item = MenuItem::with_id(app, MENU_RESTART, "重启服务", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, "退出 DnsLoom", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;

    // 交给全局状态持有：supervisor 状态变化时会刷新状态行 / 启停项文案与托盘 Tooltip
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &show_item,
            &toggle_item,
            &restart_item,
            &sep,
            &quit_item,
        ],
    )?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default_window_icon".into()))?;

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("DnsLoom — 已停止")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            MENU_SHOW => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            MENU_TOGGLE => {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    toggle_service(&app_handle).await;
                });
            }
            MENU_RESTART => {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(supervisor) = app_handle.try_state::<core::supervisor::Supervisor>() {
                        let supervisor = supervisor.inner().clone();
                        let _ = supervisor.restart(&app_handle).await;
                    }
                });
            }
            MENU_QUIT => {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(supervisor) =
                        app_handle.try_state::<core::supervisor::Supervisor>()
                    {
                        let supervisor = supervisor.inner().clone();
                        let _ = supervisor.stop(None).await;
                    }
                    app_handle.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // 左键点击托盘图标：主窗口可见且聚焦 → 隐藏；否则 → 显示并聚焦
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let visible = window.is_visible().unwrap_or(false);
                    let focused = window.is_focused().unwrap_or(false);
                    if visible && focused {
                        let _ = window.hide();
                    } else {
                        let _ = window.unminimize();
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
        })
        .build(app)?;

    // 托盘句柄与菜单项一起交给托管状态，供 supervisor 在状态变化时刷新
    app.manage(TrayStatusItem {
        item: status_item.clone(),
        toggle: toggle_item.clone(),
        tray,
    });

    Ok(())
}

/// 托盘「启动/停止」逻辑：运行中则停，否则启动
async fn toggle_service(app: &tauri::AppHandle) {
    let Some(supervisor) = app.try_state::<core::supervisor::Supervisor>() else {
        return;
    };
    let supervisor = supervisor.inner().clone();
    let status = supervisor.status().await;
    match status.state {
        models::ServiceState::Running | models::ServiceState::Starting => {
            let _ = supervisor.stop(Some(app)).await;
        }
        _ => {
            let _ = supervisor.start(app).await;
        }
    }
}


