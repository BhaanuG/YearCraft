//! Centralized reactive circadian environment controller for YearCraft.
//! Keeps time resolution, CSS token application, and automatic updates in one place.

use leptos::prelude::*;
use yearcraft_shared::environment::{resolve_environment, EnvironmentPhase, EnvironmentState};

#[derive(Clone, Copy)]
pub struct EnvironmentContext {
    pub scene_preference: RwSignal<String>,
    pub state: RwSignal<EnvironmentState>,
}

impl EnvironmentContext {
    pub fn new() -> Self {
        let initial = current_env_state("auto", "light");
        Self {
            scene_preference: RwSignal::new("auto".to_string()),
            state: RwSignal::new(initial),
        }
    }

    pub fn recompute(&self, scene_pref: &str, theme_mode: &str) {
        let next = current_env_state(scene_pref, theme_mode);
        self.state.set(next.clone());
        apply_environment_to_dom(&next);
    }
}

impl Default for EnvironmentContext {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "hydrate")]
fn local_minute_of_day() -> f32 {
    let d = js_sys::Date::new_0();
    (d.get_hours() * 60 + d.get_minutes()) as f32
}

#[cfg(not(feature = "hydrate"))]
fn local_minute_of_day() -> f32 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    (now.hour() * 60 + now.minute()) as f32
}

pub fn current_env_state(scene_pref: &str, theme_mode: &str) -> EnvironmentState {
    let fixed = match scene_pref {
        "auto" | "" => match theme_mode {
            "dark" => Some(EnvironmentPhase::Night),
            "light" => Some(EnvironmentPhase::Morning),
            _ => None,
        },
        other => EnvironmentPhase::parse(other),
    };
    resolve_environment(local_minute_of_day(), None, fixed)
}

#[cfg(feature = "hydrate")]
pub fn apply_environment_to_dom(env: &EnvironmentState) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Some(root) = doc.document_element() else {
        return;
    };
    let _ = root.set_attribute("data-env-phase", env.phase.as_str());
    let _ = root.set_attribute(
        "data-theme",
        if env.palette.is_dark { "dark" } else { "light" },
    );
    if let Ok(el) = root.dyn_into::<web_sys::HtmlElement>() {
        let s = el.style();
        let p = &env.palette;
        let _ = s.set_property("--yc-bg", &p.bg);
        let _ = s.set_property("--yc-rail", &p.rail);
        let _ = s.set_property("--yc-surface", &p.surface);
        let _ = s.set_property("--yc-surface-subtle", &p.surface_subtle);
        let _ = s.set_property("--yc-border", &p.border);
        let _ = s.set_property("--yc-ink", &p.ink);
        let _ = s.set_property("--yc-ink-secondary", &p.ink_secondary);
        let _ = s.set_property("--yc-sky-top", &p.sky_top);
        let _ = s.set_property("--yc-sky-bottom", &p.sky_bottom);
        let _ = s.set_property("--yc-horizon", &p.horizon_glow);
        let _ = s.set_property("--yc-mtn-far", &p.mountain_far);
        let _ = s.set_property("--yc-mtn-mid", &p.mountain_mid);
        let _ = s.set_property("--yc-mtn-near", &p.mountain_near);
        let _ = s.set_property("--yc-mtn-shade", &p.mountain_shade);
        let _ = s.set_property("--yc-sun-color", &p.sun_color);
        let _ = s.set_property("--yc-star-opacity", &format!("{:.2}", p.star_opacity));
        let _ = s.set_property("--yc-mist-opacity", &format!("{:.2}", p.mist_opacity));
    }
}

#[cfg(not(feature = "hydrate"))]
pub fn apply_environment_to_dom(_env: &EnvironmentState) {}
