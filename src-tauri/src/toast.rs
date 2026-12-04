use crate::AppState;
use serde::Serialize;
#[cfg(windows)]
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};
#[cfg(windows)]
use windows::Win32::Foundation::RECT;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongPtrW, SetForegroundWindow, SetWindowLongPtrW,
    SystemParametersInfoW, GWL_EXSTYLE, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastPayload {
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,
    pub theme: String,
}

#[cfg(windows)]
fn work_area(_window: &tauri::WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut rect = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
        Some((rect.left, rect.top, rect.right, rect.bottom))
    }
}

#[cfg(not(windows))]
fn work_area(window: &tauri::WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let area = monitor.work_area();
    let pos = area.position;
    let size = area.size;
    Some((
        pos.x,
        pos.y,
        pos.x + size.width as i32,
        pos.y + size.height as i32,
    ))
}

#[cfg(windows)]
fn make_no_activate(window: &tauri::WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let next = style | (WS_EX_NOACTIVATE.0 as isize) | (WS_EX_TOOLWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

#[cfg(not(windows))]
fn make_no_activate(window: &tauri::WebviewWindow) {
    let _ = window.set_visible_on_all_workspaces(true);
    let _ = window.set_focusable(false);
    let _ = window.set_ignore_cursor_events(true);
}

pub fn show(app: &AppHandle, title: &str, subtitle: Option<&str>, kind: &str) {
    let Some(window) = app.get_webview_window("toast") else {
        return;
    };
    let state = app.state::<AppState>();
    let theme = state
        .settings
        .lock()
        .map(|s| s.theme.clone())
        .unwrap_or_else(|_| "dark".into());

    if let Some((_, _, right, bottom)) = work_area(&window) {
        if let Ok(size) = window.outer_size() {
            let scale = window.scale_factor().unwrap_or(1.0);
            let margin = (16.0 * scale) as i32;
            let x = right - size.width as i32 - margin;
            let y = bottom - size.height as i32 - margin;
            let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
        }
    }

    let payload = ToastPayload {
        title: title.to_string(),
        subtitle: subtitle.map(str::to_string),
        kind: kind.to_string(),
        theme,
    };
    make_no_activate(&window);
    #[cfg(windows)]
    let previous_foreground = unsafe { GetForegroundWindow() };
    let _ = window.emit("toast:show", payload);
    let _ = window.set_always_on_top(true);
    let _ = window.show();
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        if !previous_foreground.0.is_null() && previous_foreground.0 != hwnd.0 {
            unsafe {
                let _ = SetForegroundWindow(previous_foreground);
            }
        }
    }

    let generation = state.toast_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(3450));
        let state = app.state::<AppState>();
        if state.toast_generation.load(Ordering::SeqCst) == generation {
            if let Some(window) = app.get_webview_window("toast") {
                let _ = window.hide();
            }
        }
    });
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("toast") {
        let _ = window.hide();
    }
}
