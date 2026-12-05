use crate::export;
use crate::images::{self, ImagePayload};
use crate::native_ocr;
use crate::settings::Settings;
use crate::toast;
use crate::workers::{self, Kind};
use crate::{AppState, RuntimeStatus};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::time::Instant;
#[cfg(target_os = "macos")]
use tauri::Emitter;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
fn clipboard_sequence() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
fn clipboard_sequence() -> u32 {
    0
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextResult {
    pub text: String,
    pub engine: String,
    pub ms: u64,
    pub copied: bool,
    pub warning: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormulaResult {
    pub latex: String,
    pub ms: u64,
    pub device: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableResult {
    pub rows: Vec<Vec<String>>,
    pub html: String,
    pub ms: u64,
}

#[tauri::command]
pub async fn load_clipboard_image(app: AppHandle) -> Result<ImagePayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        images::read_clipboard_image(&state.images)
    })
    .await
    .map_err(|e| format!("读取剪贴板任务失败: {e}"))?
}

#[tauri::command]
pub async fn pick_image(app: AppHandle) -> Result<Option<ImagePayload>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择图片")
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("打开文件选择器失败: {e}"))?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let bytes = std::fs::read(&path).map_err(|e| format!("读取图片失败: {e}"))?;
    let state = app.state::<AppState>();
    state.images.insert_bytes(&bytes).map(Some)
}

#[tauri::command]
pub async fn load_image_path(app: AppHandle, path: String) -> Result<ImagePayload, String> {
    let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(path))
        .await
        .map_err(|e| format!("读取图片任务失败: {e}"))?
        .map_err(|e| format!("读取图片失败: {e}"))?;
    let state = app.state::<AppState>();
    state.images.insert_bytes(&bytes)
}

#[tauri::command]
pub async fn read_file_base64(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| format!("读取文件失败: {e}"))?;
        if meta.len() > 200 * 1024 * 1024 {
            return Err("文件过大（上限 200 MB）".to_string());
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("读取文件失败: {e}"))?;
        Ok(STANDARD.encode(bytes))
    })
    .await
    .map_err(|e| format!("读取文件任务失败: {e}"))?
}

#[tauri::command]
pub async fn load_image_base64(app: AppHandle, data: String) -> Result<ImagePayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = STANDARD
            .decode(data.as_bytes())
            .map_err(|e| format!("图片解码失败: {e}"))?;
        let state = app.state::<AppState>();
        state.images.insert_bytes(&bytes)
    })
    .await
    .map_err(|e| format!("图片解码任务失败: {e}"))?
}

#[tauri::command]
pub async fn pick_file_path() -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择图片或 PDF")
            .add_filter(
                "图片或 PDF",
                &["png", "jpg", "jpeg", "webp", "bmp", "gif", "pdf"],
            )
            .pick_file()
    })
    .await
    .map_err(|e| format!("打开文件选择器失败: {e}"))?;
    Ok(picked.map(|path| path.to_string_lossy().to_string()))
}

#[cfg(target_os = "macos")]
pub fn capture_region(app: AppHandle) {
    std::thread::spawn(move || {
        let status = std::process::Command::new("/usr/sbin/screencapture")
            .args(["-i", "-c"])
            .status();
        match status {
            Ok(status) if status.success() => {
                let state = app.state::<AppState>();
                match images::read_clipboard_image(&state.images) {
                    Ok(payload) => {
                        crate::show_main(&app);
                        let _ = app.emit("capture:ready", payload);
                    }
                    Err(error) => {
                        let _ = app.emit("capture:failed", error);
                    }
                }
            }
            Ok(_) => {
                // Non-zero exit means the user pressed Esc in the selection overlay.
                let _ = app.emit("capture:cancelled", ());
            }
            Err(error) => {
                let _ = app.emit("capture:failed", format!("无法启动截图工具: {error}"));
            }
        }
    });
}

fn rapid_text(app: &AppHandle, png: &[u8]) -> Result<String, String> {
    workers::with_temp_image(png, |path| {
        let response = workers::call(
            app,
            Kind::Ocr,
            json!({ "op": "text", "image": path.to_string_lossy() }),
        )?;
        if response.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            return Err(response
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("RapidOCR 识别失败")
                .to_string());
        }
        Ok(response
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string())
    })
}

fn native_text(png: &[u8]) -> Result<Option<String>, String> {
    match native_ocr::recognize(png) {
        Ok(text) if !text.trim().is_empty() => Ok(Some(text)),
        Ok(_) => Ok(None),
        Err(error) => Err(error),
    }
}

fn recognize_text_sync(
    app: &AppHandle,
    image_id: &str,
    requested_engine: Option<&str>,
    force_copy: bool,
    clipboard_guard: Option<u32>,
) -> Result<TextResult, String> {
    let state = app.state::<AppState>();
    let stored = state.images.get(image_id)?;
    let settings = state
        .settings
        .lock()
        .map_err(|_| "配置锁失败".to_string())?
        .clone();
    let preferred = requested_engine
        .map(str::to_string)
        .unwrap_or_else(|| settings.text_engine.clone());
    let started = Instant::now();
    let mut warning: Option<String> = None;

    let (text, engine) = if preferred == "native" {
        match native_text(&stored.png) {
            Ok(Some(text)) => (text, "windows".to_string()),
            Ok(None) => {
                warning = Some("本机 OCR 未识别到文字，已自动改用 RapidOCR".to_string());
                (rapid_text(app, &stored.png)?, "rapidocr".to_string())
            }
            Err(error) => {
                warning = Some(format!("本机 OCR 不可用：{error}，已自动改用 RapidOCR"));
                (rapid_text(app, &stored.png)?, "rapidocr".to_string())
            }
        }
    } else {
        match rapid_text(app, &stored.png) {
            Ok(text) if !text.trim().is_empty() => (text, "rapidocr".to_string()),
            Ok(empty) => match native_text(&stored.png) {
                Ok(Some(text)) => {
                    warning = Some("RapidOCR 未识别到文字，已改用本机 OCR".to_string());
                    (text, "windows".to_string())
                }
                _ => {
                    warning = Some("未识别到文字".to_string());
                    (empty, "rapidocr".to_string())
                }
            },
            Err(rapid_error) => match native_text(&stored.png) {
                Ok(Some(text)) => {
                    warning = Some(format!("RapidOCR 失败：{rapid_error}，已改用本机 OCR"));
                    (text, "windows".to_string())
                }
                Ok(None) => return Err(format!("RapidOCR 失败：{rapid_error}")),
                Err(native_error) => {
                    return Err(format!(
                        "RapidOCR 失败：{rapid_error}；本机 OCR 也不可用：{native_error}"
                    ))
                }
            },
        }
    };

    let ms = started.elapsed().as_millis() as u64;
    let clipboard_changed = clipboard_guard
        .map(|sequence| clipboard_sequence() != sequence)
        .unwrap_or(false);
    if clipboard_changed {
        warning = Some(match warning {
            Some(w) => format!("{w}；剪贴板在识别期间发生变化，结果未覆盖新内容"),
            None => "剪贴板在识别期间发生变化，结果未覆盖新内容".to_string(),
        });
    }
    let should_copy = (settings.auto_copy || force_copy) && !text.trim().is_empty() && !clipboard_changed;
    let mut copied = false;
    if should_copy {
        match images::set_clipboard_text(&text) {
            Ok(()) => copied = true,
            Err(error) => {
                warning = Some(match warning {
                    Some(w) => format!("{w}；{error}"),
                    None => error,
                });
            }
        }
    }
    if copied {
        let count = text.chars().filter(|c| !c.is_whitespace()).count();
        let label = if engine == "windows" {
            "Windows OCR"
        } else {
            "RapidOCR"
        };
        toast::show(
            app,
            "已复制到剪贴板",
            Some(&format!("{count} 字 · {label} · {ms} ms")),
            "success",
        );
    }

    Ok(TextResult {
        text,
        engine,
        ms,
        copied,
        warning,
    })
}

#[tauri::command]
pub async fn recognize_text(
    app: AppHandle,
    image_id: String,
    engine: Option<String>,
) -> Result<TextResult, String> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        recognize_text_sync(&app2, &image_id, engine.as_deref(), false, None)
    })
    .await
    .map_err(|e| format!("识别任务失败: {e}"))?
}

#[tauri::command]
pub async fn recognize_formula(app: AppHandle, image_id: String) -> Result<FormulaResult, String> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let stored = state.images.get(&image_id)?;
        let settings = state
            .settings
            .lock()
            .map_err(|_| "配置锁失败".to_string())?
            .clone();
        workers::with_temp_image(&stored.png, |path| {
            let response = workers::call(
                &app2,
                Kind::Formula,
                json!({
                    "op": "formula",
                    "image": path.to_string_lossy(),
                    "beams": settings.formula_beams,
                }),
            )?;
            if response.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                return Err(response
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("公式识别失败")
                    .to_string());
            }
            Ok(FormulaResult {
                latex: response
                    .get("latex")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                ms: response.get("ms").and_then(|v| v.as_u64()).unwrap_or(0),
                device: response
                    .get("device")
                    .and_then(|v| v.as_str())
                    .unwrap_or("cpu")
                    .to_string(),
            })
        })
    })
    .await
    .map_err(|e| format!("公式识别任务失败: {e}"))?
}

#[tauri::command]
pub async fn recognize_table(app: AppHandle, image_id: String) -> Result<TableResult, String> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let stored = state.images.get(&image_id)?;
        workers::with_temp_image(&stored.png, |path| {
            let response = workers::call(
                &app2,
                Kind::Ocr,
                json!({ "op": "table", "image": path.to_string_lossy() }),
            )?;
            if response.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                return Err(response
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("表格识别失败")
                    .to_string());
            }
            let mut rows: Vec<Vec<String>> = Vec::new();
            if let Some(raw_rows) = response.get("rows").and_then(|v| v.as_array()) {
                for row in raw_rows {
                    let cells = row
                        .as_array()
                        .map(|cells| {
                            cells
                                .iter()
                                .map(|c| c.as_str().unwrap_or_default().to_string())
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    rows.push(cells);
                }
            }
            Ok(TableResult {
                rows,
                html: response
                    .get("html")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                ms: response.get("ms").and_then(|v| v.as_u64()).unwrap_or(0),
            })
        })
    })
    .await
    .map_err(|e| format!("表格识别任务失败: {e}"))?
}

#[tauri::command]
pub fn copy_text(app: AppHandle, text: String, subtitle: Option<String>) -> Result<(), String> {
    if text.is_empty() {
        return Err("没有可复制的内容".to_string());
    }
    images::set_clipboard_text(&text)?;
    toast::show(&app, "已复制到剪贴板", subtitle.as_deref(), "success");
    Ok(())
}

#[tauri::command]
pub async fn save_table_txt(rows: Vec<Vec<String>>, delimiter: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || export::save_txt(&rows, &delimiter))
        .await
        .map_err(|e| format!("导出任务失败: {e}"))?
}

#[tauri::command]
pub async fn save_table_xlsx(rows: Vec<Vec<String>>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || export::save_xlsx(&rows))
        .await
        .map_err(|e| format!("导出任务失败: {e}"))?
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "配置锁失败".to_string())
}

#[tauri::command]
pub fn update_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    let old = state
        .settings
        .lock()
        .map_err(|_| "配置锁失败".to_string())?
        .clone();
    let mut next = settings;
    if next.table_delimiter.is_empty() {
        next.table_delimiter = "|".to_string();
    }
    if !matches!(next.text_engine.as_str(), "native" | "rapid") {
        next.text_engine = "native".to_string();
    }
    if !matches!(next.theme.as_str(), "dark" | "light" | "system") {
        next.theme = "dark".to_string();
    }
    if !(1..=6).contains(&next.formula_beams) {
        next.formula_beams = 4;
    }
    next.save(&state.settings_path)?;
    *state
        .settings
        .lock()
        .map_err(|_| "配置锁失败".to_string())? = next.clone();

    let paths_changed = old.ocr_python != next.ocr_python
        || old.formula_python != next.formula_python
        || old.formula_model_dir != next.formula_model_dir;
    if paths_changed {
        workers::restart_async(app.clone(), next.preload_formula);
    } else if !old.preload_formula && next.preload_formula {
        workers::warm_async(app.clone(), Kind::Formula);
    } else if old.preload_formula && !next.preload_formula {
        workers::stop(&app, Kind::Formula);
    }
    Ok(next)
}

#[tauri::command]
pub fn get_runtime_status(app: AppHandle) -> Result<RuntimeStatus, String> {
    let state = app.state::<AppState>();
    state
        .runtime
        .lock()
        .map(|runtime| runtime.clone())
        .map_err(|_| "状态锁失败".to_string())
}

#[tauri::command]
pub fn warm_workers(app: AppHandle) {
    workers::warm_async(app.clone(), Kind::Ocr);
    workers::warm_async(app, Kind::Formula);
}

#[tauri::command]
pub fn warm_formula(app: AppHandle) {
    workers::warm_async(app, Kind::Formula);
}

#[tauri::command]
pub fn restart_workers(app: AppHandle) {
    let preload = app
        .state::<AppState>()
        .settings
        .lock()
        .map(|settings| settings.preload_formula)
        .unwrap_or(false);
    workers::restart_async(app, preload);
}

#[tauri::command]
pub fn pick_path(kind: String) -> Result<Option<String>, String> {
    let path = match kind.as_str() {
        "folder" => rfd::FileDialog::new().set_title("选择模型目录").pick_folder(),
        _ => rfd::FileDialog::new().set_title("选择文件").pick_file(),
    };
    Ok(path.map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn window_minimize(window: tauri::WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn window_toggle_maximize(window: tauri::WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
pub fn window_close(window: tauri::WebviewWindow, app: AppHandle) {
    let _ = window.hide();
    toast::show(
        &app,
        "ScanScan 仍在托盘运行",
        Some("按 Alt+Shift+O 可随时识别剪贴板图片"),
        "info",
    );
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn toast_hide(app: AppHandle) {
    toast::hide(&app);
}

#[tauri::command]
pub fn notify(app: AppHandle, title: String, subtitle: Option<String>, kind: Option<String>) {
    toast::show(
        &app,
        &title,
        subtitle.as_deref(),
        kind.as_deref().unwrap_or("success"),
    );
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

struct HotkeyBusyGuard(AppHandle);

impl Drop for HotkeyBusyGuard {
    fn drop(&mut self) {
        let state = self.0.state::<AppState>();
        state.hotkey_busy.store(false, Ordering::SeqCst);
    }
}

pub fn hotkey_clipboard_ocr(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if state.hotkey_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let _busy_guard = HotkeyBusyGuard(app.clone());
        let clipboard_guard = clipboard_sequence();
        let payload = {
            let state = app.state::<AppState>();
            images::read_clipboard_image(&state.images)
        };
        let payload = match payload {
            Ok(payload) => payload,
            Err(error) => {
                toast::show(&app, "无法识别", Some(&error), "error");
                return;
            }
        };
        match recognize_text_sync(&app, &payload.id, None, true, Some(clipboard_guard)) {
            Ok(result) if result.text.trim().is_empty() => {
                toast::show(&app, "未识别到文字", Some("试试裁剪更紧或换用 RapidOCR 引擎"), "warning");
            }
            Ok(result) if !result.copied => {
                toast::show(
                    &app,
                    "识别完成，未覆盖剪贴板",
                    Some("识别期间剪贴板发生了变化，已保留你刚复制的内容"),
                    "info",
                );
            }
            Ok(_) => {}
            Err(error) => {
                toast::show(&app, "识别失败", Some(&error), "error");
            }
        }
    });
}
