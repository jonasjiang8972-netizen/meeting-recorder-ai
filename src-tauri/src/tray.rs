//! Tray icon (F-01): start/stop from the menu bar / system tray.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

pub const TRAY_ID: &str = "main";

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "开始录音 / Start", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "打开窗口 / Open", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 / Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &show, &quit])?;
    let mut b = TrayIconBuilder::with_id(TRAY_ID).menu(&menu).tooltip("Meeting Recorder AI");
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.on_menu_event(|app, ev| match ev.id().as_ref() {
        // The UI owns the start flow (consent notice, meeting options).
        "toggle" => {
            let _ = app.emit("toggle-recording", ());
            show_main(app);
        }
        "show" => show_main(app),
        "quit" => app.exit(0),
        _ => {}
    })
    .build(app)?;
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn set_recording(app: &AppHandle, recording: bool) {
    if let Some(t) = app.tray_by_id(TRAY_ID) {
        let _ = t.set_tooltip(Some(if recording { "● 录音中 / Recording" } else { "Meeting Recorder AI" }));
    }
}
