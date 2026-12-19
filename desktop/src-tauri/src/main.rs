#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "../../bench.rs"] mod bench;
use bench::Action;
use tauri::{Manager, WebviewWindowBuilder, tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState}};
use std::sync::atomic::{AtomicBool, Ordering};

fn restore(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        let _ = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])
            .and_then(|builder| builder.build());
    }
}

#[tauri::command]
fn ready(app: tauri::AppHandle) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if !bench::enabled() || STARTED.swap(true, Ordering::Relaxed) { return; }
    bench::run(move |action| {
        if matches!(action, Action::Quit) { app.exit(0); return; }
        if let Some(w) = app.get_webview_window("main") {
            match action {
                Action::Tab(i) => { let _ = w.eval(format!("window.switchTab({i})")); }
                Action::Minimize => { let _ = w.minimize(); }
                Action::Restore => restore(&app),
                Action::Tray => { let _ = w.destroy(); }
                Action::Quit => {}
            }
        }
    });
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ready])
        .setup(|app| {
            TrayIconBuilder::new().icon(app.default_window_icon().unwrap().clone())
                .tooltip("Phoenix • Click to open, right-click to exit")
                .on_tray_icon_event(|icon, e| {
                    if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, .. } = e {
                        let app = icon.app_handle().clone();
                        match button {
                            MouseButton::Left => { std::thread::spawn(move || restore(&app)); }
                            MouseButton::Right => app.exit(0),
                            _ => {}
                        }
                    }
                }).build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!()).expect("Unable to start Phoenix")
        .run(|_, event| {
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event { api.prevent_exit(); }
        });
}
