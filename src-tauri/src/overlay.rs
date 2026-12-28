//! Floating caption window (PRD 5.13 V7, F-16): always on top, shows the last
//! sentences the recorder already emits. No extra recognition work.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "overlay";

// async: creating a window from a sync command deadlocks on Windows.
#[tauri::command]
pub async fn overlay_open(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return w.show().map_err(|e| e.to_string());
    }
    let mut b = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html#overlay".into()))
        .title("Captions")
        .inner_size(720.0, 150.0)
        .min_inner_size(320.0, 80.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false);
    // Bottom centre of the screen the main window is on.
    if let Some(m) = app.get_webview_window("main").and_then(|w| w.current_monitor().ok().flatten()) {
        let s = m.scale_factor();
        let (p, z) = (m.position().to_logical::<f64>(s), m.size().to_logical::<f64>(s));
        b = b.position(p.x + (z.width - 720.0) / 2.0, p.y + z.height - 150.0 - 90.0);
    }
    b.build().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn overlay_close(app: AppHandle) {
    close(&app);
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}
