//! MosDNS Sidecar 生命周期托管：启动 / 停止 / 重启 / 崩溃自拉起 / 状态广播。

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::config::AppPaths;
use crate::core::mosdns_gen;
use crate::models::{DnsConfig, ServiceState, ServiceStatus};

/// 崩溃保护的退避序列（秒）
const BACKOFF_SECS: [u64; 3] = [1, 3, 5];
/// 最多连续自动拉起次数
const MAX_RESTARTS: u32 = 3;

/// 内部可变状态
struct Inner {
    child: Option<Child>,
    pid: Option<u32>,
    state: ServiceState,
    last_error: Option<String>,
    restart_count: u32,
    started_at: Option<Instant>,
    /// 主动停止标记：置 true 时崩溃监控不重启
    stopping: bool,
}

/// 对外的 Sidecar 监管器（可 `clone` 后共享，内部是 Arc<Mutex<_>>）
#[derive(Clone)]
pub struct Supervisor {
    inner: Arc<Mutex<Inner>>,
    cfg: Arc<Mutex<DnsConfig>>,
    paths: AppPaths,
}

impl Supervisor {
    pub fn new(paths: AppPaths) -> Self {
        Self::with_config(paths, DnsConfig::default())
    }

    /// 用给定初始配置构造（避免在 setup 里 block_on）
    pub fn with_config(paths: AppPaths, cfg: DnsConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                pid: None,
                state: ServiceState::Stopped,
                last_error: None,
                restart_count: 0,
                started_at: None,
                stopping: false,
            })),
            cfg: Arc::new(Mutex::new(cfg)),
            paths,
        }
    }

    /// 更新内存中的配置（前端保存后调用）
    pub async fn set_config(&self, cfg: DnsConfig) {
        *self.cfg.lock().await = cfg;
    }

    /// 读取当前配置
    pub async fn get_config(&self) -> DnsConfig {
        self.cfg.lock().await.clone()
    }

    /// 生成当前状态快照（给前端）
    pub async fn status(&self) -> ServiceStatus {
        let inner = self.inner.lock().await;
        let cfg = self.cfg.lock().await;
        ServiceStatus {
            state: inner.state,
            pid: inner.pid,
            uptime_secs: inner.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0),
            last_error: inner.last_error.clone(),
            restart_count: inner.restart_count,
            listen: cfg.listen.clone(),
            api_port: cfg.api_port,
            config_path: self.paths.mosdns_yaml().display().to_string(),
        }
    }

    /// 启动（幂等）：写 yaml → 拉起 sidecar → 等待就绪。
    pub async fn start(&self, app: &AppHandle) -> Result<ServiceStatus, String> {
        {
            let inner = self.inner.lock().await;
            if matches!(inner.state, ServiceState::Running | ServiceState::Starting) {
                drop(inner);
                return Ok(self.status().await);
            }
        }

        // 1) 取配置 + 校验
        let cfg = self.cfg.lock().await.clone();
        let errors = cfg.validate();
        if !errors.is_empty() {
            let msg = errors.join(" ");
            self.set_state_error(Some(msg.clone())).await;
            self.emit_status(app).await;
            return Err(msg);
        }

        // 2) 写 runtime/mosdns.yaml
        let yaml_path = self.paths.mosdns_yaml();
        if let Some(parent) = yaml_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建 runtime 目录失败: {e}"))?;
        }
        let yaml = mosdns_gen::render_yaml_with_rules(
            &cfg,
            crate::config::rules_dir(app).ok().as_deref(),
        );
        std::fs::write(&yaml_path, yaml).map_err(|e| format!("写入 mosdns.yaml 失败: {e}"))?;
        let _ = std::fs::create_dir_all(self.paths.logs_dir());

        // 3) 清理残留进程并进入 starting
        {
            let mut inner = self.inner.lock().await;
            if let Some(child) = inner.child.as_mut() {
                let _ = child.kill().await;
                inner.child = None;
                inner.pid = None;
            }
            inner.state = ServiceState::Starting;
            inner.stopping = false;
            inner.last_error = None;
        }
        self.emit_status(app).await;

        // 4) 拉起 sidecar
        match spawn_sidecar(app, &yaml_path).await {
            Ok(child) => {
                let pid = child.id();
                let mut inner = self.inner.lock().await;
                inner.child = Some(child);
                inner.pid = pid;
                inner.started_at = Some(Instant::now());
            }
            Err(e) => {
                self.set_state_error(Some(e.clone())).await;
                self.emit_status(app).await;
                return Err(e);
            }
        }

        // 5) 等待就绪（最多 3 秒）
        let listen = cfg.listen.trim().to_string();
        if !wait_ready(&listen, Duration::from_secs(3)).await {
            let err = format!("mosdns 未能在 3 秒内就绪（监听 {listen}）");
            {
                let mut inner = self.inner.lock().await;
                inner.state = ServiceState::Error;
                inner.last_error = Some(err.clone());
            }
            self.emit_status(app).await;
            return Err(err);
        }

        {
            let mut inner = self.inner.lock().await;
            inner.state = ServiceState::Running;
            inner.restart_count = 0;
        }
        self.emit_status(app).await;

        // 6) 启动崩溃监控
        let me = self.clone();
        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            me.watch(&app_handle).await;
        });

        Ok(self.status().await)
    }

    /// 停止：发终止信号 + 等待退出，确保无僵尸进程。
    pub async fn stop(&self, app: Option<&AppHandle>) -> Result<ServiceStatus, String> {
        {
            let mut inner = self.inner.lock().await;
            inner.stopping = true;
            if let Some(child) = inner.child.as_mut() {
                let _ = child.kill().await;
            }
            inner.child = None;
            inner.pid = None;
            inner.state = ServiceState::Stopped;
            inner.started_at = None;
        }
        if let Some(app) = app {
            self.emit_status(app).await;
        }
        Ok(self.status().await)
    }

    /// 重启：先停再起。
    pub async fn restart(&self, app: &AppHandle) -> Result<ServiceStatus, String> {
        let _ = self.stop(Some(app)).await;
        tokio::time::sleep(Duration::from_millis(400)).await;
        self.start(app).await
    }

    async fn set_state_error(&self, msg: Option<String>) {
        let mut inner = self.inner.lock().await;
        inner.state = ServiceState::Error;
        inner.last_error = msg;
        inner.child = None;
        inner.pid = None;
    }

    /// 同步停止（仅用于应用退出路径，避免在事件循环里 block_on tokio）
    pub fn stop_blocking(&self) {
        let arc = self.inner.clone();
        // 在独立线程里 block_on，避免嵌套 runtime 导致 panic
        let join = std::thread::spawn(move || {
            tauri::async_runtime::block_on(async move {
                let mut inner = arc.lock().await;
                inner.stopping = true;
                if let Some(child) = inner.child.as_mut() {
                    let _ = child.start_kill();
                }
                inner.child = None;
                inner.pid = None;
                inner.state = ServiceState::Stopped;
                inner.started_at = None;
            });
        });
        let _ = join.join();
    }

    /// 广播状态给前端（事件 `dnsloom://service-status`），并同步刷新托盘状态行 / 启停项 / Tooltip
    async fn emit_status(&self, app: &AppHandle) {
        let status = self.status().await;
        let _ = app.emit("dnsloom://service-status", &status);

        // 同步托盘：状态行文案 + 启停项文案 + Tooltip
        if let Some(holder) = app.try_state::<crate::TrayStatusItem>() {
            let _ = holder.item.set_text(crate::core::tray_status_text(&status));
            let _ = holder
                .toggle
                .set_text(crate::core::tray_toggle_text(&status));
            let _ = holder
                .tray
                .set_tooltip(Some(crate::core::tray_tooltip_text(&status)));
        }
    }

    /// 崩溃监控：检测子进程非主动退出，按退避序列（1s/3s/5s）自动拉起，最多 3 次。
    async fn watch(&self, app: &AppHandle) {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;

            // 检测是否非主动退出
            let crashed = {
                let mut inner = self.inner.lock().await;
                if inner.stopping {
                    return;
                }
                match inner.child.as_mut() {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => {
                            inner.child = None;
                            inner.pid = None;
                            inner.state = ServiceState::Crashed;
                            inner.last_error = Some(format!("mosdns 异常退出: {status}"));
                            Some(true)
                        }
                        Ok(None) => Some(false),
                        Err(e) => {
                            inner.child = None;
                            inner.pid = None;
                            inner.state = ServiceState::Crashed;
                            inner.last_error = Some(format!("读取退出状态失败: {e}"));
                            Some(true)
                        }
                    },
                    None => None,
                }
            };

            match crashed {
                None => return,          // 子进程已被清理，监控结束
                Some(false) => continue, // 仍然健康
                Some(true) => {}
            }

            self.emit_status(app).await;

            // 退避重启
            let mut recovered = false;
            for secs in BACKOFF_SECS.iter() {
                tokio::time::sleep(Duration::from_secs(*secs)).await;

                {
                    let mut inner = self.inner.lock().await;
                    if inner.stopping {
                        return;
                    }
                    if inner.restart_count >= MAX_RESTARTS {
                        inner.state = ServiceState::Error;
                        inner.last_error =
                            Some(format!("连续 {MAX_RESTARTS} 次自动拉起失败，已停止重试"));
                        drop(inner);
                        self.emit_status(app).await;
                        return;
                    }
                    inner.restart_count = inner.restart_count.saturating_add(1);
                    inner.state = ServiceState::Starting;
                }
                self.emit_status(app).await;

                let yaml_path = self.paths.mosdns_yaml();
                match spawn_sidecar(app, &yaml_path).await {
                    Ok(child) => {
                        let pid = child.id();
                        let listen = self.cfg.lock().await.listen.clone();
                        {
                            let mut inner = self.inner.lock().await;
                            inner.child = Some(child);
                            inner.pid = pid;
                            inner.started_at = Some(Instant::now());
                        }
                        if wait_ready(listen.trim(), Duration::from_secs(3)).await {
                            {
                                let mut inner = self.inner.lock().await;
                                inner.state = ServiceState::Running;
                                inner.last_error = None;
                            }
                            recovered = true;
                            self.emit_status(app).await;
                            break;
                        } else {
                            let mut inner = self.inner.lock().await;
                            inner.last_error = Some("自动拉起后未能在 3 秒内就绪".to_string());
                        }
                        self.emit_status(app).await;
                    }
                    Err(e) => {
                        {
                            let mut inner = self.inner.lock().await;
                            inner.last_error = Some(e);
                        }
                        self.emit_status(app).await;
                    }
                }
            }

            if !recovered {
                {
                    let mut inner = self.inner.lock().await;
                    inner.state = ServiceState::Error;
                    inner.last_error =
                        Some(format!("连续 {MAX_RESTARTS} 次自动拉起失败，已停止重试"));
                }
                self.emit_status(app).await;
                return;
            }
        }
    }
}

/// 拉起 sidecar 进程：`mosdns start -c <yaml>`，并把 stdout/stderr 追加到日志文件。
async fn spawn_sidecar(app: &AppHandle, yaml_path: &PathBuf) -> Result<Child, String> {
    let sidecar = crate::config::sidecar_path(app)
        .ok_or_else(|| "未找到 mosdns sidecar，请先运行 scripts/fetch_mosdns.*".to_string())?;

    let log_file = log_path(app);

    let mut cmd = Command::new(&sidecar);
    cmd.arg("start").arg("-c").arg(yaml_path);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 mosdns sidecar {}: {e}", sidecar.display()))?;

    // 把 stdout / stderr 转发到日志文件
    if let Some(out) = child.stdout.take() {
        let f = open_log(&log_file);
        tauri::async_runtime::spawn(async move { pump_output(out, f).await });
    }
    if let Some(err) = child.stderr.take() {
        let f = open_log(&log_file);
        tauri::async_runtime::spawn(async move { pump_output(err, f).await });
    }

    Ok(child)
}

/// 日志路径：优先 app_data_dir/logs/mosdns.log
fn log_path(app: &AppHandle) -> PathBuf {
    if let Ok(data_dir) = app.path().app_data_dir() {
        let dir = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("mosdns.log");
    }
    std::env::temp_dir().join("mosdns.log")
}

fn open_log(path: &PathBuf) -> Option<std::fs::File> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

/// 持续把子进程输出写入日志文件
async fn pump_output<R>(mount: R, file: Option<std::fs::File>)
where
    R: tokio::io::AsyncRead + Unpin,
{
    use std::io::Write;
    use tokio::io::AsyncBufReadExt;

    let mut reader = tokio::io::BufReader::new(mount);
    let mut line = String::new();
    let mut out = file;

    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) => break,
            Ok(_) => {
                if let Some(f) = out.as_mut() {
                    let _ = f.write_all(line.as_bytes());
                    let _ = f.flush();
                }
            }
            Err(_) => break,
        }
    }
}

/// 等待监听起来：TCP 探测 + UDP 探测（udp_server 只监听 UDP，因此 UDP 兜底）
async fn wait_ready(listen: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if probe_tcp(listen).await || probe_udp(listen).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    false
}

async fn probe_tcp(addr: &str) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_millis(300), tokio::net::TcpStream::connect(addr)).await,
        Ok(Ok(_))
    )
}

async fn probe_udp(addr: &str) -> bool {
    let Ok(sock) = tokio::net::UdpSocket::bind("127.0.0.1:0").await else {
        return false;
    };
    // 最小 DNS 查询（根域 A 记录），send_to 成功即认为端口已被监听
    let query: [u8; 17] = [
        0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x00, 0x01,
    ];
    matches!(
        tokio::time::timeout(Duration::from_millis(300), sock.send_to(&query, addr)).await,
        Ok(Ok(_))
    )
}

