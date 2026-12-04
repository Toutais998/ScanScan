mod commands;
mod export;
mod images;
#[cfg(windows)]
mod native_ocr;
#[cfg(not(windows))]
#[path = "native_ocr_stub.rs"]
mod native_ocr;
mod settings;
mod toast;
mod workers;

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkerStatus {
    pub state: String,
    pub detail: String,
}

impl WorkerStatus {
    pub fn new(state: &str, detail: &str) -> Self {
        Self {
            state: state.to_string(),
            detail: detail.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub ocr: WorkerStatus,
    pub formula: WorkerStatus,
    pub native_ocr: WorkerStatus,
    pub gpu: String,
    pub warnings: Vec<String>,
}

pub struct AppState {
    pub root: PathBuf,
    pub settings_path: PathBuf,
    pub log_dir: PathBuf,
    pub settings: Mutex<settings::Settings>,
    pub images: images::ImageStore,
    pub ocr_worker: Mutex<Option<workers::Worker>>,
    pub formula_worker: Mutex<Option<workers::Worker>>,
    pub runtime: Mutex<RuntimeStatus>,
    pub toast_generation: AtomicU64,
    pub hotkey_busy: std::sync::atomic::AtomicBool,
}

fn is_sidecar_root(path: &Path) -> bool {
    path.join("sidecar").join("ocr_worker.py").is_file()
}

fn resolve_root(app: &tauri::AppHandle) -> PathBuf {
    if let Ok(value) = std::env::var("SCANSCAN_HOME") {
        let path = PathBuf::from(value);
        if is_sidecar_root(&path) {
            return path;
        }
    }
    // A bundled .app carries sidecar/ under Contents/Resources. Probe the remapped
    // layout and the _up_ layout used by relative resource declarations.
    if cfg!(target_os = "macos") {
        if let Ok(resource_dir) = app.path().resource_dir() {
            if is_sidecar_root(&resource_dir) {
                return resource_dir;
            }
            let up = resource_dir.join("_up_");
            if is_sidecar_root(&up) {
                return up;
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            if is_sidecar_root(ancestor) {
                return ancestor.to_path_buf();
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let Some(icon) = app.default_window_icon().cloned() else {
        return Ok(());
    };
    let show = MenuItem::with_id(app, "show", "打开 ScanScan", true, None::<&str>)?;
    let ocr = MenuItem::with_id(app, "ocr", "识别剪贴板图片", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    #[cfg(target_os = "macos")]
    let menu = {
        let capture = MenuItem::with_id(app, "capture", "区域截屏识别", true, None::<&str>)?;
        Menu::with_items(app, &[&capture, &show, &ocr, &separator, &quit])?
    };
    #[cfg(not(target_os = "macos"))]
    let menu = Menu::with_items(app, &[&show, &ocr, &separator, &quit])?;

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("ScanScan · 离线识别")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            #[cfg(target_os = "macos")]
            "capture" => commands::capture_region(app.clone()),
            "show" => show_main(app),
            "ocr" => commands::hotkey_clipboard_ocr(app.clone()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => {
                #[cfg(target_os = "macos")]
                commands::capture_region(tray.app_handle().clone());
                #[cfg(not(target_os = "macos"))]
                show_main(tray.app_handle());
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn setup_app_menu(app: &mut tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, PredefinedMenuItem, SubmenuBuilder};

    let application = SubmenuBuilder::new(app, "ScanScan")
        .item(&PredefinedMenuItem::about(
            app,
            Some("关于 ScanScan"),
            None,
        )?)
        .separator()
        .hide()
        .hide_others()
        .separator()
        .quit()
        .build()?;
    let edit = SubmenuBuilder::new(app, "编辑")
        .undo_with_text("撤销")
        .redo_with_text("重做")
        .cut_with_text("剪切")
        .copy_with_text("复制")
        .paste_with_text("粘贴")
        .select_all_with_text("全选")
        .build()?;
    let window = SubmenuBuilder::new(app, "窗口")
        .minimize_with_text("最小化")
        .fullscreen_with_text("全屏")
        .build()?;
    let menu = MenuBuilder::new(app)
        .items(&[&application, &edit, &window])
        .build()?;
    app.set_menu(menu)?;
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn spawn_diagnostics(app: AppHandle) {
    #[cfg(windows)]
    let handle = app.clone();
    #[cfg(windows)]
    std::thread::spawn(move || match native_ocr::available_language() {
        Ok(language) => workers::set_native_status(
            &handle,
            WorkerStatus::new("ready", &format!("Windows OCR · {language}")),
        ),
        Err(error) => {
            workers::set_native_status(
                &handle,
                WorkerStatus::new("error", &format!("本机 OCR 不可用: {error}")),
            );
            workers::append_warning(&handle, &format!("本机 OCR 不可用：{error}"));
        }
    });

    #[cfg(not(windows))]
    {
        let handle = app.clone();
        // The stub always errors off Windows; surface that message as the status detail.
        let detail = native_ocr::available_language()
            .err()
            .unwrap_or_else(|| "本机 OCR 仅 Windows 支持".to_string());
        workers::set_native_status(&handle, WorkerStatus::new("unavailable", &detail));
    }

    #[cfg(windows)]
    let handle = app.clone();
    #[cfg(windows)]
    std::thread::spawn(move || {
        let mut command = std::process::Command::new("nvidia-smi");
        command.args(["--query-gpu=name", "--format=csv,noheader"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        if let Ok(output) = command.output() {
            if output.status.success() {
                let name = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if !name.is_empty() {
                    workers::set_gpu(&handle, name);
                }
            }
        }
    });

    #[cfg(not(windows))]
    workers::set_gpu(&app, "Apple Silicon".into());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shortcut_plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                commands::hotkey_clipboard_ocr(app.clone());
            }
        })
        .build();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(shortcut_plugin)
        .setup(|app| {
            let root = resolve_root(app.handle());
            let config_dir = app.path().app_config_dir()?;
            let log_dir = config_dir.join("logs");
            let _ = std::fs::create_dir_all(&log_dir);
            let settings_path = config_dir.join("settings.json");
            let settings = settings::Settings::load(&settings_path, &root);

            app.manage(AppState {
                root,
                settings_path,
                log_dir,
                settings: Mutex::new(settings.clone()),
                images: images::ImageStore::new(),
                ocr_worker: Mutex::new(None),
                formula_worker: Mutex::new(None),
                runtime: Mutex::new(RuntimeStatus {
                    ocr: WorkerStatus::new("idle", "待启动"),
                    formula: WorkerStatus::new("idle", "待启动"),
                    native_ocr: WorkerStatus::new("checking", "检测中"),
                    gpu: "检测中".to_string(),
                    warnings: Vec::new(),
                }),
                toast_generation: AtomicU64::new(0),
                hotkey_busy: std::sync::atomic::AtomicBool::new(false),
            });

            if let Err(error) = setup_tray(app) {
                eprintln!("tray setup failed: {error}");
            }
            #[cfg(target_os = "macos")]
            {
                if let Err(error) = setup_app_menu(app) {
                    eprintln!("app menu setup failed: {error}");
                }
            }

            let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyO);
            if let Err(error) = app.global_shortcut().register(shortcut) {
                workers::append_warning(app.handle(), &format!("全局热键注册失败：{error}"));
            }

            let handle = app.handle().clone();
            spawn_diagnostics(handle.clone());
            workers::warm_async(handle.clone(), workers::Kind::Ocr);
            if settings.preload_formula {
                workers::warm_async(handle, workers::Kind::Formula);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                    toast::show(
                        window.app_handle(),
                        "ScanScan 仍在托盘运行",
                        Some("按 Alt+Shift+O 可随时识别剪贴板图片"),
                        "info",
                    );
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_clipboard_image,
            commands::pick_image,
            commands::load_image_path,
            commands::read_file_base64,
            commands::load_image_base64,
            commands::pick_file_path,
            commands::recognize_text,
            commands::recognize_formula,
            commands::recognize_table,
            commands::copy_text,
            commands::save_table_txt,
            commands::save_table_xlsx,
            commands::get_settings,
            commands::update_settings,
            commands::get_runtime_status,
            commands::warm_workers,
            commands::warm_formula,
            commands::restart_workers,
            commands::pick_path,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_close,
            commands::quit_app,
            commands::toast_hide,
            commands::notify,
            commands::show_main_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running ScanScan");
}
