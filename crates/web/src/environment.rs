//! Centralized reactive circadian & weather environment controller for YearCraft.
//! Keeps time resolution, browser geolocation (one-shot, coarsened), weather caching,
//! and CSS token application in one place across every page.

use leptos::prelude::*;
use yearcraft_shared::environment::{
    resolve_environment_with_weather, EnvironmentMode, EnvironmentPhase, EnvironmentPreferences,
    EnvironmentState, WeatherSnapshot,
};

#[cfg(feature = "hydrate")]
const PREFS_STORAGE_KEY: &str = "yc_env_prefs_v1";
#[cfg(feature = "hydrate")]
const WEATHER_STORAGE_KEY: &str = "yc_weather_cache_v1";
#[cfg(feature = "hydrate")]
const WEATHER_REFRESH_SECS: i64 = 20 * 60;

#[derive(Clone, Copy)]
pub struct EnvironmentContext {
    pub scene_preference: RwSignal<String>,
    pub prefs: RwSignal<EnvironmentPreferences>,
    pub weather: RwSignal<Option<WeatherSnapshot>>,
    pub weather_error: RwSignal<Option<String>>,
    pub weather_in_flight: RwSignal<bool>,
    pub geo_status: RwSignal<String>,
    pub state: RwSignal<EnvironmentState>,
}

impl EnvironmentContext {
    pub fn new() -> Self {
        let prefs = load_local_prefs();
        let weather = load_local_weather();
        let initial = current_env_state(&prefs.fixed_scene, &prefs.mode, &prefs, weather.as_ref());
        #[cfg(feature = "hydrate")]
        apply_environment_to_dom(&initial, &prefs);
        Self {
            scene_preference: RwSignal::new(if prefs.mode == "fixed" {
                prefs.fixed_scene.clone()
            } else {
                "auto".to_string()
            }),
            prefs: RwSignal::new(prefs),
            weather: RwSignal::new(weather),
            weather_error: RwSignal::new(None),
            weather_in_flight: RwSignal::new(false),
            geo_status: RwSignal::new(String::new()),
            state: RwSignal::new(initial),
        }
    }

    pub fn recompute(&self, scene_pref: &str, theme_mode: &str) {
        let mut p = self.prefs.get_untracked();
        // Keep legacy `theme_mode` / `scene_preference` synced when triggered from existing code.
        if scene_pref != "auto" && !scene_pref.is_empty() && p.mode != "fixed" {
            p.fixed_scene = scene_pref.to_string();
        }
        let effective_mode = if p.mode.is_empty() {
            theme_mode
        } else {
            &p.mode
        };
        let w = self.weather.get_untracked();
        let use_weather = matches!(
            EnvironmentMode::parse(effective_mode),
            EnvironmentMode::AutoTimeWeather
        );
        let next = current_env_state(
            scene_pref,
            effective_mode,
            &p,
            if use_weather { w.as_ref() } else { None },
        );
        self.state.set(next.clone());
        apply_environment_to_dom(&next, &p);
    }

    pub fn apply_preferences(&self, prefs: EnvironmentPreferences) {
        save_local_prefs(&prefs);
        self.scene_preference.set(if prefs.mode == "fixed" {
            prefs.fixed_scene.clone()
        } else {
            "auto".to_string()
        });
        let w = self.weather.get_untracked();
        let use_weather = matches!(
            EnvironmentMode::parse(&prefs.mode),
            EnvironmentMode::AutoTimeWeather
        );
        let next = current_env_state(
            &prefs.fixed_scene,
            &prefs.mode,
            &prefs,
            if use_weather { w.as_ref() } else { None },
        );
        self.prefs.set(prefs.clone());
        self.state.set(next.clone());
        apply_environment_to_dom(&next, &prefs);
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

#[cfg(feature = "hydrate")]
pub fn browser_timezone() -> String {
    let intl = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    let opts = intl.resolved_options();
    js_sys::Reflect::get(&opts, &"timeZone".into())
        .ok()
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "UTC".to_string())
}

#[cfg(not(feature = "hydrate"))]
pub fn browser_timezone() -> String {
    "UTC".to_string()
}

pub fn current_env_state(
    scene_pref: &str,
    mode: &str,
    prefs: &EnvironmentPreferences,
    weather: Option<&WeatherSnapshot>,
) -> EnvironmentState {
    let parsed_mode = EnvironmentMode::parse(mode);
    let fixed = match parsed_mode {
        EnvironmentMode::Dark => Some(EnvironmentPhase::Night),
        EnvironmentMode::Light => Some(EnvironmentPhase::Morning),
        EnvironmentMode::Fixed => EnvironmentPhase::parse(scene_pref)
            .or_else(|| EnvironmentPhase::parse(&prefs.fixed_scene)),
        EnvironmentMode::AutoTimeWeather | EnvironmentMode::AutoTime => {
            // Backward compatibility with legacy direct scene overrides
            if scene_pref != "auto" && !scene_pref.is_empty() && prefs.mode == "fixed" {
                EnvironmentPhase::parse(scene_pref)
            } else {
                None
            }
        }
    };
    let use_weather = matches!(parsed_mode, EnvironmentMode::AutoTimeWeather);
    let effective_weather = if use_weather { weather } else { None };
    // Sun position, sky gradient, horizon glow, stars & mist ALWAYS follow real local time.
    let mut live =
        resolve_environment_with_weather(local_minute_of_day(), None, None, effective_weather);
    // Appearance modes (Always Light / Always Dark / Fixed) only customize UI surface polarity,
    // never freezing the living sun or circadian sky.
    if let Some(surface_phase) = fixed {
        let surface = resolve_environment_with_weather(
            local_minute_of_day(),
            None,
            Some(surface_phase),
            None,
        );
        live.palette.bg = surface.palette.bg;
        live.palette.rail = surface.palette.rail;
        live.palette.surface = surface.palette.surface;
        live.palette.surface_subtle = surface.palette.surface_subtle;
        live.palette.border = surface.palette.border;
        live.palette.ink = surface.palette.ink;
        live.palette.ink_secondary = surface.palette.ink_secondary;
        live.palette.is_dark = surface.palette.is_dark;
    }
    live
}

#[cfg(feature = "hydrate")]
fn load_local_prefs() -> EnvironmentPreferences {
    if crate::api::local_mode() {
        return EnvironmentPreferences {
            timezone: browser_timezone(),
            ..Default::default()
        };
    }
    let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
        let mut p = EnvironmentPreferences::default();
        p.timezone = browser_timezone();
        return p;
    };
    storage
        .get_item(PREFS_STORAGE_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<EnvironmentPreferences>(&raw).ok())
        .unwrap_or_else(|| {
            let mut p = EnvironmentPreferences::default();
            p.timezone = browser_timezone();
            p
        })
}

#[cfg(not(feature = "hydrate"))]
fn load_local_prefs() -> EnvironmentPreferences {
    EnvironmentPreferences::default()
}

#[cfg(feature = "hydrate")]
fn save_local_prefs(prefs: &EnvironmentPreferences) {
    if crate::api::local_mode() {
        return;
    }
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        if let Ok(json) = serde_json::to_string(prefs) {
            let _ = storage.set_item(PREFS_STORAGE_KEY, &json);
        }
    }
}

#[cfg(not(feature = "hydrate"))]
fn save_local_prefs(_prefs: &EnvironmentPreferences) {}

#[cfg(feature = "hydrate")]
fn load_local_weather() -> Option<WeatherSnapshot> {
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten())?;
    storage
        .get_item(WEATHER_STORAGE_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<WeatherSnapshot>(&raw).ok())
}

#[cfg(not(feature = "hydrate"))]
fn load_local_weather() -> Option<WeatherSnapshot> {
    None
}

#[cfg(feature = "hydrate")]
fn save_local_weather(snapshot: &WeatherSnapshot) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        if let Ok(json) = serde_json::to_string(snapshot) {
            let _ = storage.set_item(WEATHER_STORAGE_KEY, &json);
        }
    }
}

/// Fetch weather from our cached server proxy only when needed (TTL 20m, deduplicated).
#[cfg(feature = "hydrate")]
pub fn fetch_weather_if_needed(ctx: EnvironmentContext, force: bool) {
    if ctx.weather_in_flight.get_untracked() {
        return;
    }
    let p = ctx.prefs.get_untracked();
    if p.location_mode == "disabled" {
        return;
    }
    let (Some(lat), Some(lon)) = (p.approx_lat, p.approx_lon) else {
        return;
    };
    let now_unix = (js_sys::Date::now() / 1000.0) as i64;
    if !force {
        if let Some(existing) = ctx.weather.get_untracked() {
            if now_unix - existing.fetched_at_unix < WEATHER_REFRESH_SECS && !existing.is_stale {
                return;
            }
        }
    }
    ctx.weather_in_flight.set(true);
    // Always follow the device's live timezone in auto mode (or when none is set).
    let tz = if p.location_mode == "auto" || p.timezone.trim().is_empty() || p.timezone == "UTC" {
        browser_timezone()
    } else {
        p.timezone.clone()
    };
    let label = p.city_label.clone();
    let url = format!(
        "/api/environment/weather?lat={lat:.1}&lon={lon:.1}&tz={}&label={}",
        js_sys::encode_uri_component(&tz),
        js_sys::encode_uri_component(&label)
    );
    crate::api::spawn(async move {
        match crate::api::get_json::<WeatherSnapshot>(&url).await {
            Ok(snap) => {
                save_local_weather(&snap);
                ctx.weather.set(Some(snap));
                ctx.weather_error.set(None);
                ctx.recompute(&ctx.scene_preference.get_untracked(), &p.mode);
            }
            Err(_) => {
                if let Some(mut stale) = ctx.weather.get_untracked() {
                    stale.is_stale = true;
                    ctx.weather.set(Some(stale));
                }
                ctx.weather_error.set(Some(
                    "Weather is currently unavailable — using local time.".to_string(),
                ));
            }
        }
        ctx.weather_in_flight.set(false);
    });
}

#[cfg(not(feature = "hydrate"))]
pub fn fetch_weather_if_needed(_ctx: EnvironmentContext, _force: bool) {}

/// One-shot browser Geolocation API lookup (coarsened to 0.1° for privacy; never continuous).
#[cfg(feature = "hydrate")]
pub fn request_browser_geolocation(
    ctx: EnvironmentContext,
    on_update: impl Fn(EnvironmentPreferences) + 'static,
) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        ctx.geo_status
            .set("Browser window unavailable.".to_string());
        return;
    };
    let Ok(geo) = window.navigator().geolocation() else {
        ctx.geo_status.set(
            "Geolocation is not supported in this browser. Choose a city manually.".to_string(),
        );
        return;
    };

    ctx.geo_status
        .set("Requesting approximate location...".to_string());
    let on_update_rc = std::rc::Rc::new(on_update);
    let on_update_ok = on_update_rc.clone();

    let success_cb = Closure::<dyn FnMut(web_sys::Position)>::new(move |pos: web_sys::Position| {
        let coords = pos.coords();
        let lat = yearcraft_shared::environment::round_approx_coord(coords.latitude());
        let lon = yearcraft_shared::environment::round_approx_coord(coords.longitude());
        let tz = browser_timezone();
        let mut next = ctx.prefs.get_untracked();
        next.location_mode = "auto".to_string();
        next.approx_lat = Some(lat);
        next.approx_lon = Some(lon);
        next.timezone = tz;
        next.city_label = format!("Local ({lat:.1}°, {lon:.1}°)");
        ctx.geo_status
            .set("Approximate location detected (~11 km precision).".to_string());
        ctx.apply_preferences(next.clone());
        fetch_weather_if_needed(ctx, true);
        on_update_ok(next);
    });

    let error_cb = Closure::<dyn FnMut(web_sys::PositionError)>::new(
        move |err: web_sys::PositionError| {
            let msg = match err.code() {
            1 => "Location permission denied. YearCraft continues using local timezone or a manual city.",
            2 => "Location unavailable. Choose a city manually or continue with local time.",
            _ => "Location request timed out. Falling back to local time.",
        };
            ctx.geo_status.set(msg.to_string());
        },
    );

    let options = web_sys::PositionOptions::new();
    options.set_enable_high_accuracy(false);
    options.set_maximum_age(1_800_000); // 30 minutes
    options.set_timeout(10_000);

    let _ = geo.get_current_position_with_error_callback_and_options(
        success_cb.as_ref().unchecked_ref(),
        Some(error_cb.as_ref().unchecked_ref()),
        &options,
    );
    success_cb.forget();
    error_cb.forget();
}

#[cfg(not(feature = "hydrate"))]
pub fn request_browser_geolocation(
    _ctx: EnvironmentContext,
    _on_update: impl Fn(EnvironmentPreferences) + 'static,
) {
}

#[cfg(feature = "hydrate")]
pub fn apply_environment_to_dom(env: &EnvironmentState, prefs: &EnvironmentPreferences) {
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
    let _ = root.set_attribute("data-palette", &prefs.palette);
    let _ = root.set_attribute("data-env-phase", env.phase.as_str());
    let _ = root.set_attribute(
        "data-weather",
        env.weather_condition.map(|c| c.as_str()).unwrap_or("none"),
    );
    let _ = root.set_attribute(
        "data-weather-effects",
        if prefs.weather_effects && !prefs.reduced_motion {
            "true"
        } else {
            "false"
        },
    );
    let _ = root.set_attribute(
        "data-theme",
        if env.palette.is_dark { "dark" } else { "light" },
    );
    let _ = root.set_attribute(
        "data-reduced-motion",
        if prefs.reduced_motion {
            "true"
        } else {
            "false"
        },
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
        let op = (prefs.backdrop_opacity_pct.clamp(0.0, 100.0)) / 100.0;
        let _ = s.set_property("--yc-backdrop-opacity", &format!("{op:.3}"));
    }
}

#[cfg(not(feature = "hydrate"))]
pub fn apply_environment_to_dom(_env: &EnvironmentState, _prefs: &EnvironmentPreferences) {}
