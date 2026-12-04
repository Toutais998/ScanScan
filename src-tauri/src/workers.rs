use crate::settings::Settings;
use crate::{AppState, WorkerStatus};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
fn kill_process_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(0x08000000)
        .output();
}

#[cfg(not(windows))]
fn kill_process_tree(pid: u32) {
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
}

struct TimeoutGuard {
    tx: Option<Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl TimeoutGuard {
    fn arm(pid: u32, seconds: u64) -> Self {
        let (tx, rx) = mpsc::channel::<()>();
        let handle = std::thread::spawn(move || {
            if rx.recv_timeout(Duration::from_secs(seconds)).is_err() {
                kill_process_tree(pid);
            }
        });
        Self {
            tx: Some(tx),
            handle: Some(handle),
        }
    }
}

impl Drop for TimeoutGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Ocr,
    Formula,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Ocr => "ocr",
            Kind::Formula => "formula",
        }
    }
}

pub struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    pub ready: Value,
    next_id: u64,
}

impl Worker {
    fn start(
        python: &Path,
        script: &Path,
        envs: &[(&str, String)],
        log: &Path,
        ready_timeout_secs: u64,
    ) -> Result<Self, String> {
        if !python.is_file() {
            return Err(format!("找不到 Python 解释器: {}", python.display()));
        }
        if !script.is_file() {
            return Err(format!("找不到 worker 脚本: {}", script.display()));
        }
        if let Some(parent) = log.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let mut command = Command::new(python);
        command
            .arg("-u")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("TQDM_DISABLE", "1")
            .env("SCANSCAN_WORKER_LOG", log);
        for (key, value) in envs {
            command.env(key, value);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }

        let mut child = command
            .spawn()
            .map_err(|e| format!("启动 {} worker 失败: {e}", script.display()))?;
        let child_pid = child.id();
        let ready_timeout = TimeoutGuard::arm(child_pid, ready_timeout_secs);
        let stdin = child.stdin.take().ok_or("无法连接 worker stdin")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("无法连接 worker stdout")?);
        let mut worker = Self {
            child,
            stdin,
            stdout,
            ready: Value::Null,
            next_id: 0,
        };

        let mut line = String::new();
        loop {
            line.clear();
            let read = worker
                .stdout
                .read_line(&mut line)
                .map_err(|e| format!("读取 worker 启动信息失败: {e}"))?;
            if read == 0 {
                return Err(format!(
                    "{} worker 启动时退出，请检查 Python 依赖与模型路径",
                    script.display()
                ));
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_str(trimmed)
                .map_err(|e| format!("worker 启动响应不是 JSON: {e} ({trimmed})"))?;
            match value.get("type").and_then(Value::as_str) {
                Some("ready") => {
                    drop(ready_timeout);
                    worker.ready = value;
                    return Ok(worker);
                }
                Some("fatal") => {
                    drop(ready_timeout);
                    return Err(value
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("worker 初始化失败")
                        .to_string());
                }
                _ => continue,
            }
        }
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn call(&mut self, mut request: Value) -> Result<Value, String> {
        let timeout_secs = match request.get("op").and_then(Value::as_str) {
            Some("table") => 150,
            Some("formula") => 300,
            Some("text") => 90,
            _ => 20,
        };
        let timeout = TimeoutGuard::arm(self.child.id(), timeout_secs);
        self.next_id += 1;
        let id = self.next_id;
        if let Some(object) = request.as_object_mut() {
            object.insert("id".to_string(), json!(id));
        }
        let line = serde_json::to_string(&request).map_err(|e| e.to_string())?;
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.write_all(b"\n"))
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("发送请求到 worker 失败: {e}"))?;

        loop {
            let mut response = String::new();
            let read = self
                .stdout
                .read_line(&mut response)
                .map_err(|e| format!("读取 worker 响应失败: {e}"))?;
            if read == 0 {
                return Err("worker 已退出，请重试".to_string());
            }
            let trimmed = response.trim();
            if trimmed.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_str(trimmed)
                .map_err(|e| format!("worker 响应不是 JSON: {e}"))?;
            if value.get("type").and_then(Value::as_str) == Some("fatal") {
                return Err(value
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("worker 发生致命错误")
                    .to_string());
            }
            if value.get("id").and_then(Value::as_u64) == Some(id) {
                drop(timeout);
                return Ok(value);
            }
        }
    }
}

fn start_worker_from(
    root: &Path,
    settings: &Settings,
    log_dir: &Path,
    kind: Kind,
) -> Result<Worker, String> {
    let log = log_dir.join(format!("{}-worker.log", kind.name()));
    match kind {
        Kind::Ocr => Worker::start(
            Path::new(&settings.ocr_python),
            &settings.ocr_script(root),
            &[],
            &log,
            120,
        ),
        Kind::Formula => {
            let mut env = vec![
                ("HF_HUB_OFFLINE", "1".to_string()),
                ("TRANSFORMERS_OFFLINE", "1".to_string()),
                (
                    "SCANSCAN_TEXTELLER_MODEL",
                    settings.formula_model_dir.clone(),
                ),
            ];
            if let Ok(device) = std::env::var("SCANSCAN_TEXTELLER_DEVICE") {
                if !device.is_empty() {
                    env.push(("SCANSCAN_TEXTELLER_DEVICE", device));
                }
            }
            Worker::start(
                Path::new(&settings.formula_python),
                &settings.formula_script(root),
                &env,
                &log,
                300,
            )
        }
    }
}

fn mutex_for<'a>(
    state: &'a AppState,
    kind: Kind,
) -> &'a std::sync::Mutex<Option<Worker>> {
    match kind {
        Kind::Ocr => &state.ocr_worker,
        Kind::Formula => &state.formula_worker,
    }
}

fn set_status(app: &AppHandle, kind: Kind, status: WorkerStatus) {
    let state = app.state::<AppState>();
    let mut runtime = match state.runtime.lock() {
        Ok(runtime) => runtime,
        Err(_) => return,
    };
    match kind {
        Kind::Ocr => runtime.ocr = status,
        Kind::Formula => runtime.formula = status,
    }
}

pub fn append_warning(app: &AppHandle, message: &str) {
    let state = app.state::<AppState>();
    let mut runtime = match state.runtime.lock() {
        Ok(runtime) => runtime,
        Err(_) => return,
    };
    if !runtime.warnings.iter().any(|w| w == message) {
        runtime.warnings.push(message.to_string());
    }
}

pub fn set_native_status(app: &AppHandle, status: WorkerStatus) {
    let state = app.state::<AppState>();
    let mut runtime = match state.runtime.lock() {
        Ok(runtime) => runtime,
        Err(_) => return,
    };
    runtime.native_ocr = status;
}

pub fn set_gpu(app: &AppHandle, gpu: String) {
    let state = app.state::<AppState>();
    let mut runtime = match state.runtime.lock() {
        Ok(runtime) => runtime,
        Err(_) => return,
    };
    runtime.gpu = gpu;
}

pub fn ensure(app: &AppHandle, kind: Kind) -> Result<(), String> {
    let state = app.state::<AppState>();
    let root = state.root.clone();
    let settings = state
        .settings
        .lock()
        .map_err(|_| "配置锁失败".to_string())?
        .clone();
    if matches!(kind, Kind::Formula) && !Path::new(&settings.formula_python).is_file() {
        set_status(
            app,
            kind,
            WorkerStatus::new("unavailable", "未配置 TexTeller（设置 → 路径）"),
        );
        return Err("TexTeller 未配置：请在设置 → 路径中选择 TexTeller Python 解释器".to_string());
    }
    let log_dir = state.log_dir.clone();

    let mut guard = mutex_for(&state, kind)
        .lock()
        .map_err(|_| "worker 锁失败".to_string())?;
    let needs_spawn = match guard.as_mut() {
        Some(worker) => !worker.alive(),
        None => true,
    };
    if !needs_spawn {
        return Ok(());
    }
    if let Some(mut dead) = guard.take() {
        dead.kill();
    }

    set_status(app, kind, WorkerStatus::new("loading", "正在启动 Python worker…"));
    match start_worker_from(&root, &settings, &log_dir, kind) {
        Ok(worker) => {
            let detail = match kind {
                Kind::Ocr => {
                    let table = worker
                        .ready
                        .get("table")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if table {
                        "RapidOCR + RapidTable 就绪".to_string()
                    } else {
                        "RapidOCR 就绪，表格模型不可用".to_string()
                    }
                }
                Kind::Formula => {
                    let device = worker
                        .ready
                        .get("deviceName")
                        .and_then(Value::as_str)
                        .unwrap_or("本机");
                    format!("TexTeller 就绪 · {device}")
                }
            };
            *guard = Some(worker);
            drop(guard);
            set_status(app, kind, WorkerStatus::new("ready", &detail));
            Ok(())
        }
        Err(error) => {
            drop(guard);
            set_status(app, kind, WorkerStatus::new("error", &error));
            Err(error)
        }
    }
}

pub fn stop(app: &AppHandle, kind: Kind) {
    let state = app.state::<AppState>();
    let mutex = mutex_for(&state, kind);
    if let Ok(mut guard) = mutex.lock() {
        if let Some(mut worker) = guard.take() {
            worker.kill();
        }
    }
    set_status(app, kind, WorkerStatus::new("idle", "已停止"));
}

pub fn restart_async(app: AppHandle, preload_formula: bool) {
    std::thread::spawn(move || {
        reset(&app);
        let _ = ensure(&app, Kind::Ocr);
        if preload_formula {
            let _ = ensure(&app, Kind::Formula);
        }
    });
}

pub fn warm_async(app: AppHandle, kind: Kind) {
    std::thread::spawn(move || {
        let _ = ensure(&app, kind);
    });
}

pub fn reset(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.ocr_worker.lock() {
        if let Some(mut worker) = guard.take() {
            worker.kill();
        }
    }
    if let Ok(mut guard) = state.formula_worker.lock() {
        if let Some(mut worker) = guard.take() {
            worker.kill();
        }
    }
    set_status(app, Kind::Ocr, WorkerStatus::new("idle", "待启动"));
    set_status(app, Kind::Formula, WorkerStatus::new("idle", "待启动"));
}

pub fn call(app: &AppHandle, kind: Kind, request: Value) -> Result<Value, String> {
    ensure(app, kind)?;
    let state = app.state::<AppState>();
    let result = {
        let mut guard = mutex_for(&state, kind)
            .lock()
            .map_err(|_| "worker 锁失败".to_string())?;
        let worker = guard.as_mut().ok_or("worker 尚未就绪")?;
        let result = worker.call(request);
        if result.is_err() && !worker.alive() {
            *guard = None;
        }
        result
    };
    match &result {
        Ok(_) => {
            let detail = match kind {
                Kind::Ocr => "RapidOCR / RapidTable 就绪",
                Kind::Formula => "TexTeller 就绪",
            };
            set_status(app, kind, WorkerStatus::new("ready", detail));
        }
        Err(error) => set_status(app, kind, WorkerStatus::new("error", error)),
    }
    result
}

pub fn with_temp_image<T>(
    png: &[u8],
    action: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let mut dir = std::env::temp_dir().join("scanscan");
    if !dir.to_string_lossy().is_ascii() {
        #[cfg(windows)]
        {
            dir = PathBuf::from(r"C:\ProgramData\ScanScan\tmp");
        }
        #[cfg(not(windows))]
        {
            dir = PathBuf::from("/tmp/scanscan");
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败: {e}"))?;
    let path = dir.join(format!("{}.png", uuid::Uuid::new_v4()));
    std::fs::write(&path, png).map_err(|e| format!("写入临时图片失败: {e}"))?;
    let result = action(&path);
    let _ = std::fs::remove_file(&path);
    result
}
