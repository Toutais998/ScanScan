use crate::export;
use crate::images::{self, ImagePayload};
use crate::native_ocr;
use crate::settings::Settings;
use crate::toast;
use crate::workers::{self, Kind};
use crate::{AppState, PdfDocument, RuntimeStatus};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;
use serde_json::json;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPayload {
    pub doc_id: String,
    pub page_count: u32,
    pub page_index: u32,
    pub page: ImagePayload,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedInput {
    pub kind: String,
    pub image: Option<ImagePayload>,
    pub pdf: Option<PdfPayload>,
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

fn is_pdf_file(path: &Path) -> bool {
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
    {
        return true;
    }
    let mut header = [0u8; 5];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .is_ok()
        && &header == b"%PDF-"
}

fn worker_error(response: &serde_json::Value, fallback: &str) -> String {
    response
        .get("error")
        .and_then(|value| value.as_str())
        .unwrap_or(fallback)
        .to_string()
}

fn pdf_info_sync(app: &AppHandle, path: &Path) -> Result<u32, String> {
    let response = workers::call(
        app,
        Kind::Ocr,
        json!({ "op": "pdf_info", "path": path.to_string_lossy() }),
    )?;
    if response.get("ok").and_then(|value| value.as_bool()) != Some(true) {
        return Err(worker_error(&response, "PDF 打开失败"));
    }
    response
        .get("pageCount")
        .and_then(|value| value.as_u64())
        .map(|count| count as u32)
        .filter(|count| *count > 0)
        .ok_or_else(|| "PDF 没有可识别的页面".to_string())
}

fn pdf_page_sync(app: &AppHandle, path: &Path, page_index: u32) -> Result<ImagePayload, String> {
    let response = workers::call(
        app,
        Kind::Ocr,
        json!({
            "op": "pdf_page",
            "path": path.to_string_lossy(),
            "page": page_index,
            "dpi": 200,
        }),
    )?;
    if response.get("ok").and_then(|value| value.as_bool()) != Some(true) {
        return Err(worker_error(&response, "PDF 页面渲染失败"));
    }
    let png_base64 = response
        .get("png")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "PDF 页面渲染结果为空".to_string())?;
    let png = BASE64
        .decode(png_base64)
        .map_err(|error| format!("PDF 页面解码失败: {error}"))?;
    let state = app.state::<AppState>();
    state.images.insert_bytes(&png)
}

fn load_pdf_sync(app: &AppHandle, path: &Path) -> Result<PdfPayload, String> {
    if !path.is_file() {
        return Err(format!("PDF 文件不存在: {}", path.display()));
    }
    let page_count = pdf_info_sync(app, path)?;
    let page = pdf_page_sync(app, path, 0)?;
    let doc_id = Uuid::new_v4().to_string();
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let state = app.state::<AppState>();
    {
        let mut pdfs = state
            .pdfs
            .lock()
            .map_err(|_| "PDF 文档锁失败".to_string())?;
        if pdfs.len() >= 8 {
            if let Some(oldest) = pdfs.keys().next().cloned() {
                pdfs.remove(&oldest);
            }
        }
        pdfs.insert(
            doc_id.clone(),
            PdfDocument {
                path: canonical,
                page_count,
            },
        );
    }
    Ok(PdfPayload {
        doc_id,
        page_count,
        page_index: 0,
        page,
    })
}

fn load_pdf_page_sync(
    app: &AppHandle,
    doc_id: &str,
    page_index: u32,
) -> Result<ImagePayload, String> {
    let (path, page_count) = {
        let state = app.state::<AppState>();
        let pdfs = state
            .pdfs
            .lock()
            .map_err(|_| "PDF 文档锁失败".to_string())?;
        let document = pdfs
            .get(doc_id)
            .ok_or_else(|| "PDF 已失效，请重新拖入".to_string())?;
        (document.path.clone(), document.page_count)
    };
    if page_index >= page_count {
        return Err(format!("PDF 页码超出范围: {}/{}", page_index + 1, page_count));
    }
    pdf_page_sync(app, &path, page_index)
}

fn load_input_sync(app: &AppHandle, path: &Path) -> Result<LoadedInput, String> {
    if is_pdf_file(path) {
        return Ok(LoadedInput {
            kind: "pdf".to_string(),
            image: None,
            pdf: Some(load_pdf_sync(app, path)?),
        });
    }
    let bytes = std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"))?;
    let image = app.state::<AppState>().images.insert_bytes(&bytes)?;
    Ok(LoadedInput {
        kind: "image".to_string(),
        image: Some(image),
        pdf: None,
    })
}

#[tauri::command]
pub async fn pick_input(app: AppHandle) -> Result<Option<LoadedInput>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择图片或 PDF")
            .add_filter("图片或 PDF", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "pdf"])
            .pick_file()
    })
    .await
    .map_err(|error| format!("打开文件选择器失败: {error}"))?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || load_input_sync(&app, &path))
        .await
        .map_err(|error| format!("读取文件任务失败: {error}"))?
        .map(Some)
}

#[tauri::command]
pub async fn load_input_path(app: AppHandle, path: String) -> Result<LoadedInput, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || load_input_sync(&app, Path::new(&path)))
        .await
        .map_err(|error| format!("读取文件任务失败: {error}"))?
}

#[tauri::command]
pub async fn load_pdf_page(
    app: AppHandle,
    doc_id: String,
    page_index: u32,
) -> Result<ImagePayload, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || load_pdf_page_sync(&app, &doc_id, page_index))
        .await
        .map_err(|error| format!("加载 PDF 页面失败: {error}"))?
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
        workers::with_temp_image(&stored.png, |path| {
            let response = workers::call(
                &app2,
                Kind::Formula,
                json!({ "op": "formula", "image": path.to_string_lossy(), "beams": 4 }),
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
    workers::restart_async(app, true);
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
