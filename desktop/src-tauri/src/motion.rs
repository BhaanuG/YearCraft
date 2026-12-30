//! Pure Rust desktop screen-walk controller (drives actual Tauri window motion).

use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, Position};

#[derive(Clone)]
pub struct MotionState {
    pub enabled: bool,
    pub character: String,
    pub action: String,
    pub paused_ticks: u32,
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            enabled: true,
            character: "sprout".to_string(),
            action: "idle".to_string(),
            paused_ticks: 0,
        }
    }
}

pub type SharedMotion = Arc<Mutex<MotionState>>;

struct Profile {
    speed: f64,
    hop: f64,
    walk: bool,
}

fn profile(char_name: &str, action: &str) -> Profile {
    // Action-specific physics so every wellness pose moves uniquely
    match action {
        "sleeping" | "breathing" | "eye_rest" | "sitting" => {
            return Profile { speed: 0.0, hop: 0.0, walk: false };
        }
        "entering" | "leaving" => {
            return Profile { speed: 2.0, hop: 14.0, walk: true };
        }
        "celebrating" | "encouragement" => {
            return Profile { speed: 1.5, hop: 16.0, walk: true };
        }
        "gentle_reminder" | "waving" => {
            return Profile { speed: 1.2, hop: 5.0, walk: true };
        }
        "drinking_water" | "mood_check" | "thinking" => {
            return Profile { speed: 0.4, hop: 1.5, walk: true };
        }
        _ => {}
    }
    match char_name {
        "tiger" => Profile { speed: 2.2, hop: 2.0, walk: true },
        "rabbit" => Profile { speed: 2.8, hop: 13.0, walk: true },
        "lion" => Profile { speed: 1.4, hop: 1.0, walk: true },
        "elephant" => Profile { speed: 0.9, hop: 3.0, walk: true },
        "panda" => Profile { speed: 1.1, hop: 2.0, walk: true },
        "custom" => Profile { speed: 1.9, hop: 6.0, walk: true },
        _ => Profile { speed: 0.0, hop: 0.0, walk: false },
    }
}

pub fn spawn_motion_loop(app: AppHandle, state: SharedMotion) {
    std::thread::spawn(move || {
        let mut dir = 1.0_f64;
        let mut phase = 0.0_f64;
        let mut base_y: Option<f64> = None;

        loop {
            std::thread::sleep(Duration::from_millis(45));
            let (enabled, char_name, action) = match state.lock() {
                Ok(mut s) => {
                    if s.paused_ticks > 0 {
                        s.paused_ticks -= 1;
                        continue;
                    }
                    (s.enabled, s.character.clone(), s.action.clone())
                }
                Err(_) => continue,
            };
            if !enabled {
                base_y = None;
                continue;
            }
            let p = profile(&char_name, &action);
            if !p.walk {
                base_y = None;
                continue;
            }
            let Some(win) = app.get_webview_window("sprout") else {
                continue;
            };
            let scale = win.scale_factor().unwrap_or(1.0);
            let Ok(pos) = win.outer_position() else {
                continue;
            };
            let Ok(Some(mon)) = win.current_monitor() else {
                continue;
            };
            let mpos = mon.position();
            let msize = mon.size();
            let min_x = mpos.x as f64 / scale + 12.0;
            let max_x = (mpos.x + msize.width as i32) as f64 / scale - 222.0;
            let mut x = pos.x as f64 / scale;
            let y_base = *base_y.get_or_insert(pos.y as f64 / scale);

            x += dir * p.speed;
            if x >= max_x {
                x = max_x;
                dir = -1.0;
                let _ = win.emit("walk-dir", "left");
            } else if x <= min_x {
                x = min_x;
                dir = 1.0;
                let _ = win.emit("walk-dir", "right");
            }
            phase += 0.22;
            let dy = -(phase.sin().abs()) * p.hop;
            let _ = win.set_position(Position::Logical(LogicalPosition::new(x, y_base + dy)));
        }
    });
}
