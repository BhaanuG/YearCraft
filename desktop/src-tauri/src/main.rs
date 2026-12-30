#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod characters;
mod motion;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, Size,
    State,
};

static CLICK_THROUGH: AtomicBool = AtomicBool::new(false);

/// Resize while keeping the bottom-center anchored and clamping inside the active monitor.
#[tauri::command]
fn set_expanded(window: tauri::WebviewWindow, expanded: bool) -> Result<(), String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let (target_lw, target_lh) = if expanded {
        (336.0_f64, 444.0_f64)
    } else {
        (210.0_f64, 176.0_f64)
    };
    let old_pos = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(80, 80));
    let old_size = window
        .outer_size()
        .unwrap_or(PhysicalSize::new((210.0 * scale) as u32, (176.0 * scale) as u32));

    let new_pw = (target_lw * scale).round() as i32;
    let new_ph = (target_lh * scale).round() as i32;

    // Anchor bottom-center so Sprout stays planted while the panel opens upward
    let center_x = old_pos.x + (old_size.width as i32) / 2;
    let bottom_y = old_pos.y + (old_size.height as i32);
    let mut new_x = center_x - new_pw / 2;
    let mut new_y = bottom_y - new_ph;

    if let Ok(Some(mon)) = window.current_monitor() {
        let mpos = mon.position();
        let msize = mon.size();
        let margin = (8.0 * scale).round() as i32;
        let max_x = mpos.x + (msize.width as i32) - new_pw - margin;
        let max_y = mpos.y + (msize.height as i32) - new_ph - margin;
        new_x = new_x.max(mpos.x + margin).min(max_x.max(mpos.x + margin));
        new_y = new_y.max(mpos.y + margin).min(max_y.max(mpos.y + margin));
    }

    let _ = window.set_position(Position::Physical(PhysicalPosition::new(new_x, new_y)));
    window
        .set_size(Size::Logical(LogicalSize::new(target_lw, target_lh)))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_always_on_top(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    window.set_always_on_top(enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_click_through(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    CLICK_THROUGH.store(enabled, Ordering::Relaxed);
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_custom_poses() -> Vec<String> {
    let dir = std::path::Path::new("desktop/src/animations/custom");
    let alt = std::path::Path::new("src/animations/custom");
    let target = if dir.is_dir() { dir } else { alt };
    let mut poses = Vec::new();
    if let Ok(entries) = std::fs::read_dir(target) {
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase());
            if matches!(ext.as_deref(), Some("png") | Some("svg")) {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    poses.push(name.to_string());
                }
            }
        }
    }
    poses.sort();
    poses
}

const ALL_STATES: &[&str] = &[
    "idle",
    "walking",
    "waving",
    "sitting",
    "sleeping",
    "waking_up",
    "drinking_water",
    "stretching",
    "breathing",
    "eye_rest",
    "mood_check",
    "thinking",
    "encouragement",
    "celebrating",
    "gentle_reminder",
    "entering",
    "leaving",
];

#[tauri::command]
fn resolve_custom_pose(state: String) -> Option<String> {
    let poses = list_custom_poses();
    if poses.is_empty() {
        return None;
    }
    let find_stem = |stem: &str| {
        poses.iter().find(|f| {
            std::path::Path::new(f)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case(stem))
                .unwrap_or(false)
        })
    };
    // 1. Exact state-name match (supports up to 17 distinct named poses)
    if let Some(exact) = find_stem(&state) {
        return Some(format!("./animations/custom/{exact}"));
    }
    // 2. Semantic alias match
    let alias = match state.as_str() {
        "walking" | "stretching" => "running",
        "waving" | "waking_up" => "waving",
        "entering" | "leaving" => "flying",
        "drinking_water" => "eating",
        "gentle_reminder" => "playful",
        "mood_check" | "thinking" => "thinking",
        "celebrating" | "encouragement" => "celebrating",
        _ => "idle",
    };
    if let Some(found) = find_stem(alias) {
        return Some(format!("./animations/custom/{found}"));
    }
    // 3. Deterministic 1-to-1 unique slot across ALL poses in custom/ (never repeats idle for all states)
    let idx = ALL_STATES
        .iter()
        .position(|s| *s == state.as_str())
        .unwrap_or(0);
    let chosen = &poses[idx % poses.len()];
    Some(format!("./animations/custom/{chosen}"))
}

#[tauri::command]
fn render_character(name: String, state: Option<String>) -> String {
    let custom_url = if name == "custom" {
        resolve_custom_pose(state.unwrap_or_else(|| "idle".to_string()))
    } else {
        None
    };
    characters::render_svg(&name, custom_url.as_deref())
}

#[tauri::command]
fn set_motion_state(
    motion: State<'_, motion::SharedMotion>,
    enabled: bool,
    character: String,
    action: Option<String>,
) {
    if let Ok(mut m) = motion.lock() {
        m.enabled = enabled;
        m.character = character;
        if let Some(a) = action {
            m.action = a;
        }
    }
}

#[tauri::command]
fn get_monitor_bounds(window: tauri::WebviewWindow) -> Result<(f64, f64, f64, f64), String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    if let Ok(Some(mon)) = window.current_monitor() {
        let p = mon.position();
        let s = mon.size();
        return Ok((
            p.x as f64 / scale,
            p.y as f64 / scale,
            s.width as f64 / scale,
            s.height as f64 / scale,
        ));
    }
    Ok((0.0, 0.0, 1280.0, 720.0))
}

#[tauri::command]
fn get_position(window: tauri::WebviewWindow) -> Result<(f64, f64), String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    Ok((pos.x as f64 / scale, pos.y as f64 / scale))
}

#[tauri::command]
fn set_position(window: tauri::WebviewWindow, x: f64, y: f64) -> Result<(), String> {
    if let Ok(Some(mon)) = window.current_monitor() {
        let scale = window.scale_factor().unwrap_or(1.0);
        let mpos = mon.position();
        let msize = mon.size();
        let min_x = mpos.x as f64 / scale;
        let min_y = mpos.y as f64 / scale;
        let max_x = (mpos.x + msize.width as i32) as f64 / scale - 160.0;
        let max_y = (mpos.y + msize.height as i32) as f64 / scale - 140.0;
        let cx = x.max(min_x).min(max_x.max(min_x));
        let cy = y.max(min_y).min(max_y.max(min_y));
        return window
            .set_position(Position::Logical(LogicalPosition::new(cx, cy)))
            .map_err(|e| e.to_string());
    }
    window
        .set_position(Position::Logical(LogicalPosition::new(x, y)))
        .map_err(|e| e.to_string())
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
    let shared_motion: motion::SharedMotion = Arc::new(Mutex::new(motion::MotionState::default()));
    let motion_for_setup = Arc::clone(&shared_motion);

    tauri::Builder::default()
        .manage(shared_motion)
        .invoke_handler(tauri::generate_handler![
            set_expanded,
            set_always_on_top,
            set_click_through,
            list_custom_poses,
            resolve_custom_pose,
            render_character,
            set_motion_state,
            get_monitor_bounds,
            get_position,
            set_position,
            start_drag,
            open_yearcraft,
            quit_companion
        ])
        .setup(move |app| {
            motion::spawn_motion_loop(app.handle().clone(), motion_for_setup);
            let toggle = MenuItem::with_id(app, "toggle", "Show / Hide Sprout", true, None::<&str>)?;
            let click_through = MenuItem::with_id(
                app,
                "click_through",
                "Toggle Click-Through",
                true,
                None::<&str>,
            )?;
            let mute30 = MenuItem::with_id(app, "mute30", "Mute for 30 Minutes", true, None::<&str>)?;
            let open_web = MenuItem::with_id(app, "open", "Open Year Craft Health", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Companion", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle, &click_through, &mute30, &open_web, &quit])?;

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
                    "click_through" => {
                        if let Some(win) = app.get_webview_window("sprout") {
                            let next = !CLICK_THROUGH.load(Ordering::Relaxed);
                            CLICK_THROUGH.store(next, Ordering::Relaxed);
                            let _ = win.set_ignore_cursor_events(next);
                            let _ = win.emit("click-through-changed", next);
                        }
                    }
                    "mute30" => {
                        if let Some(win) = app.get_webview_window("sprout") {
                            let _ = win.emit("mute-minutes", 30);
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
