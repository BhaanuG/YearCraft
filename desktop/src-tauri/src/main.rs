#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    LogicalSize, Manager, Size,
};

#[tauri::command]
fn set_expanded(window: tauri::WebviewWindow, expanded: bool) -> Result<(), String> {
    let size = if expanded {
        Size::Logical(LogicalSize::new(300.0, 410.0))
    } else {
        Size::Logical(LogicalSize::new(210.0, 180.0))
    };
    window.set_size(size).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_always_on_top(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    window.set_always_on_top(enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn start_drag(window: tauri::WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn open_yearcraft() -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", "http://127.0.0.1:3000/Health"])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn quit_companion(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            set_expanded,
            set_always_on_top,
            start_drag,
            open_yearcraft,
            quit_companion
        ])
        .setup(|app| {
            let toggle = MenuItem::with_id(app, "toggle", "Show / Hide Sprout", true, None::<&str>)?;
            let open_web = MenuItem::with_id(app, "open", "Open Year Craft Health", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Companion", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle, &open_web, &quit])?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Year Craft — Sprout Companion")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => {
                        if let Some(win) = app.get_webview_window("sprout") {
                            if win.is_visible().unwrap_or(true) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                    }
                    "open" => {
                        let _ = open_yearcraft();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running Year Craft desktop companion");
}
