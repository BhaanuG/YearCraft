//! Settings page — profile, living time/location/weather environment, and security controls.

use super::UpdatePrefsBody;
use crate::{api, components::Card, environment, AuthState};
use leptos::prelude::*;
use yearcraft_shared::{
    environment::{EnvironmentPhase, GeocodedCity, CURATED_CITIES},
    SessionInfo,
};

#[component]
pub fn SettingsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let env_ctx = expect_context::<environment::EnvironmentContext>();
    let (sessions, set_sessions) = signal(Vec::<SessionInfo>::new());
    let prefs_ready = RwSignal::new(false);
    let (intel_prefs, set_intel_prefs) =
        signal(yearcraft_shared::intelligence::IntelligencePreferences::default());
    let (city_query, set_city_query) = signal(String::new());
    let (city_results, set_city_results) = signal(Vec::<GeocodedCity>::new());
    let (searching_city, set_searching_city) = signal(false);

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(ip) = api::get_json::<
                    yearcraft_shared::intelligence::IntelligencePreferences,
                >("/api/intelligence/preferences")
                .await
                {
                    set_intel_prefs.set(ip);
                    prefs_ready.set(true);
                }
            });
        }
    });

    let save_intel_prefs = move |next: yearcraft_shared::intelligence::IntelligencePreferences| {
        if !prefs_ready.get_untracked() {
            return;
        }
        let previous = intel_prefs.get_untracked();
        prefs_ready.set(false);
        set_intel_prefs.set(next.clone());
        if auth.user_id.get_untracked().is_some() {
            api::spawn(async move {
                match api::send_json::<_, yearcraft_shared::intelligence::IntelligencePreferences>(
                    "PUT",
                    "/api/intelligence/preferences",
                    &next,
                )
                .await
                {
                    Ok(saved) => set_intel_prefs.set(saved),
                    Err(e) => {
                        set_intel_prefs.set(previous);
                        auth.show_toast(e)
                    }
                }
                prefs_ready.set(true);
            });
        }
    };

    let appearance_error = RwSignal::new(false);
    let persist_env = move |next: yearcraft_shared::environment::EnvironmentPreferences| {
        env_ctx.apply_preferences(next.clone());
        if auth.user_id.get_untracked().is_some() {
            api::spawn(async move {
                let result = api::send_json::<
                    _,
                    yearcraft_shared::environment::EnvironmentPreferences,
                >("PUT", "/api/preferences/environment", &next)
                .await;
                appearance_error.set(result.is_err());
            });
        }
    };

    let profile_editing = RwSignal::new(false);
    let custom_goal_name = RwSignal::new(String::new());
    let custom_goal_amount = RwSignal::new("1".to_string());
    let custom_goal_unit = RwSignal::new("times".to_string());
    let custom_goals: RwSignal<Vec<(String, String, String)>> = RwSignal::new({
        #[cfg(feature = "hydrate")]
        {
            web_sys::window()
                .filter(|_| !api::local_mode())
                .and_then(|w| w.local_storage().ok().flatten())
                .and_then(|s| s.get_item("yc_custom_targets_v1").ok().flatten())
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default()
        }
        #[cfg(not(feature = "hydrate"))]
        {
            Vec::new()
        }
    });
    let persist_custom_goals_local = move |_items: &Vec<(String, String, String)>| {
        #[cfg(feature = "hydrate")]
        if api::local_mode() {
            return;
        }
        #[cfg(feature = "hydrate")]
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            if let Ok(raw) = serde_json::to_string(_items) {
                let _ = s.set_item("yc_custom_targets_v1", &raw);
            }
        }
    };
    let persist_custom_goals = move |items: &Vec<(String, String, String)>| {
        persist_custom_goals_local(items);
        if auth.user_id.get_untracked().is_some() {
            let payload = items.clone();
            api::spawn(async move {
                let _ = api::send_json::<_, Vec<(String, String, String)>>(
                    "PUT",
                    "/api/preferences/custom-targets",
                    &payload,
                )
                .await;
            });
        }
    };
    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(ct) = api::get_json::<Vec<(String, String, String)>>(
                    "/api/preferences/custom-targets",
                )
                .await
                {
                    custom_goals.set(ct.clone());
                    persist_custom_goals_local(&ct);
                }
            });
        }
    });
    let add_custom_goal = move |name: String, amount: String, unit: String| {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let amount = if amount.trim().is_empty() {
            "1".to_string()
        } else {
            amount.trim().to_string()
        };
        let unit = if unit.trim().is_empty() {
            "times".to_string()
        } else {
            unit.trim().to_string()
        };
        custom_goals.update(|list| {
            list.push((name, amount, unit));
            persist_custom_goals(list);
        });
    };
    let suggestions: [(&'static str, &'static str, &'static str); 9] = [
        ("Steps", "10000", "steps"),
        ("Water", "8", "glasses"),
        ("Sleep", "8", "hours"),
        ("Focus", "90", "minutes"),
        ("Reading", "20", "pages"),
        ("Meditation", "10", "minutes"),
        ("Walking", "30", "minutes"),
        ("Stretching", "10", "minutes"),
        ("Screen-free", "60", "minutes"),
    ];

    let accents = [
        ("Forest Sage", "#2d5a43"),
        ("Terracotta", "#b4533c"),
        ("Slate Ink", "#2f4858"),
        ("Warm Plum", "#6b4c6a"),
        ("Amber Ochre", "#9a6b2f"),
    ];

    let active_section = RwSignal::new("profile");
    Effect::new(move |_| {
        let owner = auth.user_id.get();
        set_sessions.set(Vec::new());
        if owner.is_some() && active_section.get() == "security" {
            api::spawn(async move {
                let result = api::get_json::<Vec<SessionInfo>>("/api/auth/sessions").await;
                if auth.user_id.try_get_untracked() == Some(owner)
                    && active_section.try_get_untracked() == Some("security")
                {
                    match result {
                        Ok(list) => set_sessions.set(list),
                        Err(_) => auth
                            .show_toast("Could not load active sessions. Check your connection."),
                    }
                }
            });
        }
    });
    let section_btn = move |id: &'static str, label: &'static str| {
        #[cfg(feature = "hydrate")]
        let slug = label.replace(' ', "-").replace('&', "And");
        let href = format!("#{id}");
        view! {
            <a
                href=href
                class=move || if active_section.get() == id { "active" } else { "" }
                style="display:block;padding:8px 12px;border-radius:8px;text-decoration:none;font-size:0.87rem;font-weight:500;white-space:nowrap;border:0;background:transparent;"
                on:click=move |ev: leptos::ev::MouseEvent| {
                    ev.prevent_default();
                    active_section.set(id);
                    profile_editing.set(false);
                    #[cfg(feature = "hydrate")]
                    {
                        if let Some(win) = web_sys::window() {
                            if let Ok(hist) = win.history() {
                                let user = auth.username_slug();
                                let now = chrono::Local::now();
                                let url = format!(
                                    "/Settings/{slug}/{user}/{}/{}/{}.rs",
                                    now.format("%Y"),
                                    now.format("%B"),
                                    now.format("%d")
                                );
                                let _ = hist.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
                            }
                        }
                    }
                }
            >{label}</a>
        }
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Workspace"</div>
                <h1>"Settings"</h1>
                <p class="yc-subtle yc-mt-1">"Manage each section independently."</p>
            </div>
        </header>

        <div class="yc-settings-layout">
            <nav class="yc-settings-nav" aria-label="Settings sections">
                <div class="yc-settings-nav-label">"Sections"</div>
                {section_btn("profile", "Profile")}
                {section_btn("targets", "Targets & Schedule")}
                {section_btn("appearance", "Environment")}
                {section_btn("companion", "Companion")}
                {section_btn("location", "Location & Weather")}
                {section_btn("intelligence", "Intelligence")}
                {section_btn("security", "Security")}
                {section_btn("account", "Data & Account")}
            </nav>

            <div class="yc-settings-content">
                <div style:display=move || if active_section.get() == "profile" { "block" } else { "none" }>
                <Card>
                    <div id="profile" class="yc-settings-section">
                        <h2>"Profile"</h2>
                        <p class="yc-subtle yc-mt-1">"How YearCraft greets you each day."</p>
                        <form
                            class="yc-stack yc-mt-2"
                            on:submit=move |ev: leptos::ev::SubmitEvent| {
                                ev.prevent_default();
                                if !profile_editing.get_untracked() {
                                    profile_editing.set(true);
                                    return;
                                }
                                if auth.user_id.get().is_none() {
                                    auth.auth_modal_open.set(true);
                                    return;
                                }
                                let body = UpdatePrefsBody {
                                    display_name: auth.display_name.get(),
                                    year_word: auth.year_word.get(),
                                    primary_color: auth.primary_color.get(),
                                    secondary_color: auth.secondary_color.get(),
                                    theme_mode: auth.theme_mode.get(),
                                    scene_preference: Some(auth.scene_preference.get()),
                                    reduced_motion: auth.reduced_motion.get(),
                                    onboarding_completed: Some(true),
                                };
                                api::spawn(async move {
                                    match api::send_json::<_, yearcraft_shared::UserPreferences>(
                                        "PUT",
                                        "/api/preferences",
                                        &body,
                                    )
                                    .await
                                    {
                                        Ok(prefs) => {
                                            auth.apply_prefs(prefs);
                                            profile_editing.set(false);
                                            auth.show_toast("Profile saved.");
                                        }
                                        Err(e) => auth.show_toast(e),
                                    }
                                });
                            }
                        >
                            <div class="yc-form-grid-2">
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Display name"</label>
                                    <input type="text" class="yc-input" placeholder="Your name" disabled=move || !profile_editing.get() prop:value=move || auth.display_name.get() on:input=move |ev| auth.display_name.set(event_target_value(&ev))/>
                                </div>
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Personal word for 2027"</label>
                                    <input type="text" class="yc-input" placeholder="e.g. Steady, Curious, Build" disabled=move || !profile_editing.get() prop:value=move || auth.year_word.get() on:input=move |ev| auth.year_word.set(event_target_value(&ev))/>
                                </div>
                            </div>
                            <div class="yc-row yc-mt-1">
                                <button type="submit" class="yc-btn yc-btn-sm yc-btn-primary">
                                    {move || if profile_editing.get() { "Save" } else { "Edit" }}
                                </button>
                            </div>
                        </form>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "targets" { "block" } else { "none" }>
                <Card>
                    <div id="targets" class="yc-settings-section">
                        <h2>"Personal Targets & Schedule"</h2>
                        <p class="yc-subtle yc-mt-1">
                            "Customize what you want to track each day — pick a suggestion or type your own goal, amount, and unit."
                        </p>
                        <div class="yc-eyebrow yc-mt-2">"Quick suggestions"</div>
                        <div class="yc-row yc-mt-1" style="flex-wrap:wrap;gap:6px">
                            {suggestions.into_iter().map(|(label, amount, unit)| {
                                view! {
                                    <button
                                        type="button"
                                        class="yc-btn yc-btn-sm"
                                        on:click=move |_| add_custom_goal(label.to_string(), amount.to_string(), unit.to_string())
                                    >{format!("+ {label} ({amount} {unit})")}</button>
                                }
                            }).collect_view()}
                        </div>
                        <div class="yc-row yc-mt-2" style="gap:8px;flex-wrap:wrap">
                            <input type="text" class="yc-input" style="flex:2;min-width:140px" placeholder="Type any goal or question (e.g. Read every night)" prop:value=move || custom_goal_name.get() on:input=move |ev| custom_goal_name.set(event_target_value(&ev))/>
                            <input type="number" min="1" class="yc-input yc-num" style="width:90px" placeholder="Amount" prop:value=move || custom_goal_amount.get() on:input=move |ev| custom_goal_amount.set(event_target_value(&ev))/>
                            <input type="text" class="yc-input" style="width:110px" placeholder="Unit" prop:value=move || custom_goal_unit.get() on:input=move |ev| custom_goal_unit.set(event_target_value(&ev))/>
                            <button
                                type="button"
                                class="yc-btn yc-btn-sm yc-btn-primary"
                                on:click=move |_| {
                                    add_custom_goal(custom_goal_name.get_untracked(), custom_goal_amount.get_untracked(), custom_goal_unit.get_untracked());
                                    custom_goal_name.set(String::new());
                                }
                            >"Add"</button>
                        </div>
                        <Show when=move || !custom_goals.get().is_empty()>
                            <div class="yc-stack yc-mt-2" style="gap:6px">
                                {move || custom_goals.get().into_iter().enumerate().map(|(idx, (name, amount, unit))| {
                                    view! {
                                        <div class="yc-row" style="justify-content:space-between;padding:8px 10px;border:1px solid var(--yc-border);border-radius:8px;background:var(--yc-surface-subtle)">
                                            <span><strong>{name}</strong>" · "{format!("{amount} {unit}")}</span>
                                            <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| {
                                                custom_goals.update(|list| {
                                                    if idx < list.len() { list.remove(idx); }
                                                    persist_custom_goals(list);
                                                });
                                            }>"Remove"</button>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </Show>
                        <form
                            class="yc-stack yc-mt-3"
                            on:submit=move |ev: leptos::ev::SubmitEvent| {
                                ev.prevent_default();
                                if auth.user_id.get().is_none() {
                                    auth.auth_modal_open.set(true);
                                    return;
                                }
                                let t = auth.targets.get_untracked();
                                api::spawn(async move {
                                    match api::send_json::<_, yearcraft_shared::PersonalTargets>(
                                        "PUT",
                                        "/api/preferences/targets",
                                        &t,
                                    )
                                    .await
                                    {
                                        Ok(saved) => {
                                            auth.targets.set(saved);
                                            auth.show_toast("Personal targets saved.");
                                        }
                                        Err(e) => auth.show_toast(e),
                                    }
                                });
                            }
                        >
                            <div class="yc-form-grid-2">
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Daily water target (glasses)"</label>
                                    <input
                                        type="number" min="1" max="30" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().water_target_glasses.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i16>() {
                                                auth.targets.update(|t| t.water_target_glasses = v.clamp(1, 30));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Daily steps target"</label>
                                    <input
                                        type="number" min="500" max="100000" step="500" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().steps_target.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                                auth.targets.update(|t| t.steps_target = v.clamp(500, 100_000));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Daily sleep target (hours)"</label>
                                    <input
                                        type="number" min="3" max="16" step="0.5" class="yc-input yc-num"
                                        prop:value=move || format!("{:.1}", auth.targets.get().sleep_target_hours)
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                auth.targets.update(|t| t.sleep_target_hours = v.clamp(3.0, 16.0));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-eyebrow">"Daily focus target (minutes)"</label>
                                    <input
                                        type="number" min="10" max="720" step="10" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().focus_target_minutes.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                                auth.targets.update(|t| t.focus_target_minutes = v.clamp(10, 720));
                                            }
                                        }
                                    />
                                </div>
                            </div>

                            <div class="yc-eyebrow yc-mt-2">"Custom day-phase start hours (0–23)"</div>
                            <div class="yc-form-grid-2">
                                <div class="yc-field">
                                    <label class="yc-subtle">"Morning starts (hour)"</label>
                                    <input
                                        type="number" min="0" max="23" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().morning_start_hour.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i16>() {
                                                auth.targets.update(|t| t.morning_start_hour = v.clamp(0, 23));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-subtle">"Afternoon starts (hour)"</label>
                                    <input
                                        type="number" min="0" max="23" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().afternoon_start_hour.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i16>() {
                                                auth.targets.update(|t| t.afternoon_start_hour = v.clamp(0, 23));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-subtle">"Evening starts (hour)"</label>
                                    <input
                                        type="number" min="0" max="23" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().evening_start_hour.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i16>() {
                                                auth.targets.update(|t| t.evening_start_hour = v.clamp(0, 23));
                                            }
                                        }
                                    />
                                </div>
                                <div class="yc-field">
                                    <label class="yc-subtle">"Night starts (hour)"</label>
                                    <input
                                        type="number" min="0" max="23" class="yc-input yc-num"
                                        prop:value=move || auth.targets.get().night_start_hour.to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i16>() {
                                                auth.targets.update(|t| t.night_start_hour = v.clamp(0, 23));
                                            }
                                        }
                                    />
                                </div>
                            </div>
                            <div class="yc-row yc-mt-1">
                                <button type="submit" class="yc-btn yc-btn-sm yc-btn-primary">"Save targets & schedule"</button>
                            </div>
                        </form>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "appearance" { "block" } else { "none" }>
                <Card>
                    <div id="appearance" class="yc-settings-section">
                        <h2>"Appearance & Living Environment"</h2>
                            <p role="alert">{move ||appearance_error.get().then_some("Appearance preview only. Could not save. Please try again.")}</p>
                            <fieldset class="yc-palettes"><legend>"Palette · follows the lighting mode below"</legend>
                            {[("natural","Mountain","#ddd3ad","#374344"),("grove","Fern","#cddfc2","#23392f"),("glacier","Alpine","#c7dfeb","#203347"),("clay","Terracotta","#efcdb8","#442d29")].into_iter().map(|(key,name,a,b)|view!{
                            <button type="button" aria-pressed=move ||(env_ctx.prefs.get().palette==key).to_string() on:click=move |_|{let mut p=env_ctx.prefs.get_untracked();p.palette=key.into();persist_env(p);}><span style=format!("background:linear-gradient(110deg,{a} 50%,{b} 50%)")></span>{name}</button>
                            }).collect_view()}</fieldset>
                        <p class="yc-subtle yc-mt-1">"Time determines the primary lighting across YearCraft. Weather gently refines the atmosphere."</p>
                        <div class="yc-row yc-mt-2">
                            <div class="yc-seg yc-seg-wrap">
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().mode == "auto_time_weather" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        auth.theme_mode.set("system".into());
                                        auth.scene_preference.set("auto".into());
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.mode = "auto_time_weather".into();
                                        persist_env(p);
                                        environment::fetch_weather_if_needed(env_ctx, false);
                                    }
                                >"Time & Weather"</button>
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().mode == "auto_time" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        auth.theme_mode.set("system".into());
                                        auth.scene_preference.set("auto".into());
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.mode = "auto_time".into();
                                        persist_env(p);
                                    }
                                >"Time Only"</button>
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().mode == "light" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        auth.theme_mode.set("light".into());
                                        auth.scene_preference.set("auto".into());
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.mode = "light".into();
                                        persist_env(p);
                                    }
                                >"Always Light"</button>
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().mode == "dark" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        auth.theme_mode.set("dark".into());
                                        auth.scene_preference.set("auto".into());
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.mode = "dark".into();
                                        persist_env(p);
                                    }
                                >"Always Dark"</button>
                            </div>
                        </div>

                        <div class="yc-row-between yc-mt-3">
                            <div class="yc-eyebrow">"Fixed scene preview"</div>
                            <Show
                                when=move || env_ctx.prefs.get().mode == "fixed"
                                fallback=|| view! { <span class="yc-subtle">"Automatic mode active"</span> }
                            >
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm"
                                    on:click=move |_| {
                                        auth.theme_mode.set("system".into());
                                        auth.scene_preference.set("auto".into());
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.mode = "auto_time_weather".into();
                                        persist_env(p);
                                        environment::fetch_weather_if_needed(env_ctx, false);
                                        auth.show_toast("Switched back to Automatic (Time & Weather).");
                                    }
                                >"Reset to Auto"</button>
                            </Show>
                        </div>
                        <div class="yc-phase-grid yc-mt-1">
                            {EnvironmentPhase::ALL.into_iter().map(|phase| {
                                let p_str = phase.as_str();
                                let pal = yearcraft_shared::environment::resolve_environment(phase.anchor_minute(), None, Some(phase)).palette;
                                let bg_style = format!("background:linear-gradient(180deg, {} 0%, {} 100%)", pal.sky_top, pal.sky_bottom);
                                view! {
                                    <button
                                        type="button"
                                        class=move || {
                                            let cur = env_ctx.prefs.get();
                                            if cur.mode == "fixed" && cur.fixed_scene == p_str { "yc-phase-card active" } else { "yc-phase-card" }
                                        }
                                        on:click=move |_| {
                                            auth.scene_preference.set(p_str.to_string());
                                            let mut p = env_ctx.prefs.get_untracked();
                                            p.mode = "fixed".into();
                                            p.fixed_scene = p_str.to_string();
                                            persist_env(p);
                                        }
                                    >
                                        <span class="yc-phase-swatch" style=bg_style></span>
                                        <span class="yc-phase-label">{phase.label()}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>

                        <div class="yc-eyebrow yc-mt-3">"Background artwork visibility"</div>
                        <div class="yc-row yc-mt-1">
                            <input
                                type="range"
                                min="0"
                                max="100"
                                step="1"
                                class="yc-range"
                                prop:value=move || format!("{:.0}", env_ctx.prefs.get().backdrop_opacity_pct)
                                on:input=move |ev| {
                                    if let Ok(val) = event_target_value(&ev).parse::<f32>() {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.backdrop_opacity_pct = val.clamp(0.0, 100.0);
                                        env_ctx.apply_preferences(p);
                                    }
                                }
                                on:change=move |ev| {
                                    if let Ok(val) = event_target_value(&ev).parse::<f32>() {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.backdrop_opacity_pct = val.clamp(0.0, 100.0);
                                        persist_env(p);
                                    }
                                }
                            />
                            <span class="yc-muted yc-num">{move || format!("{:.0}%", env_ctx.prefs.get().backdrop_opacity_pct)}</span>
                        </div>

                        <div class="yc-eyebrow yc-mt-3">"Accent color"</div>
                        <div class="yc-swatch-row yc-mt-1">
                            {accents.into_iter().map(|(label, hex)| view! {
                                <button
                                    type="button"
                                    class=move || if auth.primary_color.get().eq_ignore_ascii_case(hex) { "yc-swatch active" } else { "yc-swatch" }
                                    on:click=move |_| {
                                        auth.primary_color.set(hex.to_string());
                                        api::apply_theme_to_dom(
                                            &auth.theme_mode.get_untracked(),
                                            hex,
                                            &auth.secondary_color.get_untracked(),
                                            auth.reduced_motion.get_untracked(),
                                        );
                                        if auth.user_id.get_untracked().is_some() {
                                            let body = UpdatePrefsBody {
                                                display_name: auth.display_name.get_untracked(),
                                                year_word: auth.year_word.get_untracked(),
                                                primary_color: hex.to_string(),
                                                secondary_color: auth.secondary_color.get_untracked(),
                                                theme_mode: auth.theme_mode.get_untracked(),
                                                scene_preference: Some(auth.scene_preference.get_untracked()),
                                                reduced_motion: auth.reduced_motion.get_untracked(),
                                                onboarding_completed: Some(true),
                                            };
                                            api::spawn(async move {
                                                let _ = api::send_json::<_, yearcraft_shared::UserPreferences>("PUT", "/api/preferences", &body).await;
                                            });
                                        }
                                    }
                                >
                                    <span class="yc-swatch-dot" style=format!("background:{hex}")></span>
                                    <span>{label}</span>
                                </button>
                            }).collect_view()}
                        </div>

                        <div class="yc-stack yc-mt-3">
                            <label class="yc-check-label">
                                <input
                                    type="checkbox"
                                    class="yc-checkbox"
                                    prop:checked=move || env_ctx.prefs.get().weather_effects
                                    on:change=move |_| {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.weather_effects = !p.weather_effects;
                                        persist_env(p);
                                    }
                                />
                                <span>"Subtle weather effects (stars on clear nights, light rain & snow)"</span>
                            </label>
                            <label class="yc-check-label">
                                <input
                                    type="checkbox"
                                    class="yc-checkbox"
                                    prop:checked=move || env_ctx.prefs.get().reduced_motion
                                    on:change=move |_| {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.reduced_motion = !p.reduced_motion;
                                        auth.reduced_motion.set(p.reduced_motion);
                                        persist_env(p);
                                    }
                                />
                                <span>"Reduce motion and transitions"</span>
                            </label>
                        </div>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "location" { "block" } else { "none" }>
                <Card>
                    <div id="location" class="yc-settings-section">
                        <h2>"Location & Weather"</h2>
                        <p class="yc-subtle yc-mt-1">
                            "Optional. Used only to compute accurate local sunrise, sunset, and subtle weather tones. Coordinates are rounded to ~11 km and never stored as location history."
                        </p>

                        <div class="yc-row yc-mt-2" style="gap:10px;flex-wrap:wrap">
                            <div class="yc-seg yc-seg-wrap">
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().location_mode == "auto" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.location_mode = "auto".into();
                                        p.mode = "auto_time_weather".into();
                                        let has_coords = p.approx_lat.is_some() && p.approx_lon.is_some();
                                        env_ctx.weather_error.set(None);
                                        persist_env(p);
                                        if has_coords {
                                            environment::fetch_weather_if_needed(env_ctx, true);
                                        }
                                        environment::request_browser_geolocation(env_ctx, move |updated| {
                                            persist_env(updated);
                                        });
                                        env_ctx.geo_status.set("Auto sync enabled — updating location & weather automatically.".into());
                                    }
                                >"Auto sync"</button>
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().location_mode == "manual" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.location_mode = "manual".into();
                                        p.mode = "auto_time_weather".into();
                                        env_ctx.weather_error.set(None);
                                        env_ctx.geo_status.set("Manual sync — choose a city or click Sync now whenever you want to update.".into());
                                        persist_env(p);
                                    }
                                >"Manual sync"</button>
                                <button
                                    type="button"
                                    class=move || if env_ctx.prefs.get().location_mode == "disabled" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| {
                                        let mut p = env_ctx.prefs.get_untracked();
                                        p.location_mode = "disabled".into();
                                        p.mode = "auto_time".into();
                                        p.approx_lat = None;
                                        p.approx_lon = None;
                                        p.city_label = String::new();
                                        #[cfg(feature = "hydrate")]
                                        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                                            let _ = s.remove_item("yc_weather_cache_v1");
                                        }
                                        env_ctx.weather.set(None);
                                        env_ctx.weather_error.set(None);
                                        env_ctx.geo_status.set("Location & weather sync turned off.".into());
                                        persist_env(p);
                                    }
                                >"Off"</button>
                            </div>
                            <Show when=move || env_ctx.prefs.get().location_mode != "disabled">
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm yc-btn-primary"
                                    on:click=move |_| {
                                        env_ctx.weather_error.set(None);
                                        let p = env_ctx.prefs.get_untracked();
                                        if p.approx_lat.is_none() || p.approx_lon.is_none() {
                                            env_ctx.geo_status.set("Requesting approximate location...".into());
                                            environment::request_browser_geolocation(env_ctx, move |updated| {
                                                persist_env(updated);
                                            });
                                        } else {
                                            env_ctx.geo_status.set("Refreshing weather for your saved location...".into());
                                            environment::fetch_weather_if_needed(env_ctx, true);
                                        }
                                        auth.show_toast("Syncing location & weather...");
                                    }
                                >"Sync now"</button>
                            </Show>
                        </div>

                        <Show when=move || env_ctx.prefs.get().location_mode == "manual">
                            <div class="yc-stack yc-mt-2" style="gap:10px">
                                <form
                                    class="yc-inline-form"
                                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                                        ev.prevent_default();
                                        let q = city_query.get().trim().to_string();
                                        if q.chars().count() < 2 {
                                            return;
                                        }
                                        set_searching_city.set(true);
                                        api::spawn(async move {
                                            let url = format!("/api/environment/geocode?q={}", q.replace(' ', "%20"));
                                            match api::get_json::<Vec<GeocodedCity>>(&url).await {
                                                Ok(list) => set_city_results.set(list),
                                                Err(e) => env_ctx.geo_status.set(e),
                                            }
                                            set_searching_city.set(false);
                                        });
                                    }
                                >
                                    <input
                                        type="text"
                                        class="yc-input"
                                        placeholder="Search any city worldwide (e.g. Pune, Berlin, Kyoto)..."
                                        prop:value=city_query
                                        on:input=move |ev| set_city_query.set(event_target_value(&ev))
                                    />
                                    <button type="submit" class="yc-btn yc-btn-sm" disabled=searching_city>
                                        {move || if searching_city.get() { "Searching..." } else { "Search" }}
                                    </button>
                                </form>

                                <Show when=move || !city_results.get().is_empty()>
                                    <div class="yc-row">
                                        <For each=move || city_results.get() key=|c| (c.label.clone(), (c.lat * 10.0) as i32) let:city>
                                            <button
                                                type="button"
                                                class="yc-btn yc-btn-sm"
                                                on:click=move |_| {
                                                    let mut p = env_ctx.prefs.get_untracked();
                                                    p.location_mode = "manual".into();
                                                    p.city_label = city.label.clone();
                                                    p.approx_lat = Some(city.lat);
                                                    p.approx_lon = Some(city.lon);
                                                    p.timezone = city.timezone.clone();
                                                    persist_env(p);
                                                    set_city_results.set(Vec::new());
                                                    set_city_query.set(String::new());
                                                    environment::fetch_weather_if_needed(env_ctx, true);
                                                }
                                            >{city.label.clone()}</button>
                                        </For>
                                    </div>
                                </Show>

                                <div class="yc-row">
                                    <select
                                        class="yc-select"
                                        on:change=move |ev| {
                                            let label = event_target_value(&ev);
                                            if let Some(city) = CURATED_CITIES.iter().find(|c| c.label == label) {
                                                let mut p = env_ctx.prefs.get_untracked();
                                                p.location_mode = "manual".into();
                                                p.city_label = city.label.to_string();
                                                p.approx_lat = Some(city.lat);
                                                p.approx_lon = Some(city.lon);
                                                p.timezone = city.timezone.to_string();
                                                persist_env(p);
                                                environment::fetch_weather_if_needed(env_ctx, true);
                                            }
                                        }
                                    >
                                        <option value="">"Or choose a preset city…"</option>
                                        {CURATED_CITIES.iter().map(|c| {
                                            let lbl = c.label;
                                            view! {
                                                <option value=lbl selected=move || env_ctx.prefs.get().city_label == lbl>{lbl}</option>
                                            }
                                        }).collect_view()}
                                    </select>
                                    <button
                                        type="button"
                                        class="yc-btn yc-btn-sm"
                                        on:click=move |_| environment::fetch_weather_if_needed(env_ctx, true)
                                    >"Refresh weather"</button>
                                </div>
                            </div>
                        </Show>

                        <Show when=move || !env_ctx.geo_status.get().is_empty()>
                            <p class="yc-subtle yc-mt-2">{move || env_ctx.geo_status.get()}</p>
                        </Show>

                        <Show when=move || env_ctx.weather.get().is_some()>
                            {move || env_ctx.weather.get().map(|w| view! {
                                <div class="yc-weather-pill yc-mt-2">
                                    <strong>{format!("{:.0}°C · {}", w.temperature_c, w.condition.label())}</strong>
                                    <span>{format!("Clouds {}%", w.cloud_cover_pct)}</span>
                                    {if w.precipitation_mm > 0.0 {
                                        format!("· {:.1} mm precip", w.precipitation_mm)
                                    } else {
                                        String::new()
                                    }}
                                    {if !w.location_label.is_empty() {
                                        format!("· {}", w.location_label)
                                    } else {
                                        String::new()
                                    }}
                                    {if w.is_stale { "· Cached (offline)" } else { "" }}
                                </div>
                            })}
                        </Show>

                        <Show when=move || env_ctx.weather_error.get().is_some()>
                            <p class="yc-subtle yc-mt-1">{move || env_ctx.weather_error.get().unwrap_or_default()}</p>
                        </Show>

                        <p class="yc-subtle yc-mt-2">
                            "Weather & geocoding data by "
                            <a href="https://open-meteo.com/" target="_blank" rel="noopener noreferrer" style="color:var(--yc-accent);text-decoration:underline">"Open-Meteo.com"</a>
                            " (free, non-commercial use · no API key required)."
                        </p>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "intelligence" { "block" } else { "none" }>
                <Card>
                    <div id="intelligence" class="yc-settings-section">
                        <h2>"Personal Intelligence & Consent"</h2>
                        <p class="yc-subtle yc-mt-1">
                            "Choose which modules YearCraft may analyze locally on the server to generate explainable suggestions. Disabling a category immediately stops it from contributing."
                        </p>
                        <div class="yc-stack yc-mt-2">
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.enabled = !p.enabled; save_intel_prefs(p);
                                }/>
                                <span>"Enable Insights & Next Steps"</span>
                            </label>
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().finance_enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.finance_enabled = !p.finance_enabled; save_intel_prefs(p);
                                }/>
                                <span>"Finances & savings feasibility"</span>
                            </label>
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().goals_enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.goals_enabled = !p.goals_enabled; save_intel_prefs(p);
                                }/>
                                <span>"Goals & approaching deadlines"</span>
                            </label>
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().scheduling_enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.scheduling_enabled = !p.scheduling_enabled; save_intel_prefs(p);
                                }/>
                                <span>"Schedule workload & overdue tasks"</span>
                            </label>
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().habits_enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.habits_enabled = !p.habits_enabled; save_intel_prefs(p);
                                }/>
                                <span>"Habits & gentle momentum"</span>
                            </label>
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" disabled=move || !prefs_ready.get() prop:checked=move || intel_prefs.get().wellness_enabled on:change=move |_| {
                                    let mut p = intel_prefs.get_untracked(); p.wellness_enabled = !p.wellness_enabled; save_intel_prefs(p);
                                }/>
                                <span>"Wellness & sleep observations (requires 5+ logs; never medical advice)"</span>
                            </label>
                        </div>
                        <div class="yc-row yc-mt-2">
                            <button
                                type="button"
                                class="yc-btn yc-btn-sm"
                                on:click=move |_| {
                                    api::spawn(async move {
                                        match api::send_empty("DELETE", "/api/intelligence/feedback").await {
                                            Ok(_) => auth.show_toast("Dismissed recommendations restored."),
                                            Err(e) => auth.show_toast(e),
                                        }
                                    });
                                }
                            >"Reset dismissed insights"</button>
                        </div>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "security" { "block" } else { "none" }>
                <Card>
                    <div id="security" class="yc-settings-section">
                        <h2>"Security & Active Sessions"</h2>
                        <p class="yc-subtle yc-mt-1">"Review how your account is protected and manage every signed-in browser or device."</p>

                        <div class="yc-row yc-mt-2" style="gap:8px;flex-wrap:wrap">
                            <span class="yc-weather-pill"><strong>"Argon2id"</strong>" · password hashing"</span>
                            <span class="yc-weather-pill"><strong>"HttpOnly"</strong>" · SameSite=Lax session cookies"</span>
                            <span class="yc-weather-pill">
                                <strong>{move || sessions.get().len().to_string()}</strong>
                                {move || if sessions.get().len() == 1 { " active session" } else { " active sessions" }}
                            </span>
                        </div>

                        <div class="yc-row-between yc-mt-3">
                            <div class="yc-eyebrow">"Signed-in devices"</div>
                            <div class="yc-row" style="gap:6px">
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm"
                                    on:click=move |_| {
                                        api::spawn(async move {
                                            match api::get_json::<Vec<SessionInfo>>("/api/auth/sessions").await {
                                                Ok(list) => {
                                                    set_sessions.set(list);
                                                    auth.show_toast("Sessions refreshed.");
                                                }
                                                Err(e) => auth.show_toast(e),
                                            }
                                        });
                                    }
                                >"Refresh"</button>
                                <Show when=move || sessions.get().iter().any(|s| !s.is_current)>
                                    <button
                                        type="button"
                                        class="yc-btn yc-btn-sm"
                                        style="color:var(--yc-danger);border-color:rgba(180,60,50,0.35)"
                                        on:click=move |_| {
                                            let others: Vec<_> = sessions.get_untracked().into_iter().filter(|s| !s.is_current).map(|s| s.id).collect();
                                            api::spawn(async move {
                                                for sid in &others {
                                                    let _ = api::send_empty("DELETE", &format!("/api/auth/sessions/{sid}")).await;
                                                }
                                                set_sessions.update(|l| l.retain(|x| x.is_current));
                                                auth.show_toast("Signed out all other devices.");
                                            });
                                        }
                                    >"Sign out other devices"</button>
                                </Show>
                            </div>
                        </div>

                        <div class="yc-mt-2">
                            <Show
                                when=move || !sessions.get().is_empty()
                                fallback=|| view! { <p class="yc-subtle">"Sign in to manage active sessions."</p> }
                            >
                                <ul class="yc-list">
                                    <For each=move || sessions.get() key=|s| s.id let:s>
                                        <li class="yc-task-row" style="gap:10px">
                                            <div class="yc-stack" style="gap:2px;min-width:0;flex:1">
                                                <span class="yc-ellipsis" style="font-weight:500">
                                                    {if s.is_current { "This browser (current session)".to_string() } else { s.user_agent.clone().unwrap_or_else(|| "Signed-in browser".into()) }}
                                                </span>
                                                <span class="yc-subtle">{format!("Session ID: {}", &s.id.to_string()[..8])}</span>
                                            </div>
                                            <Show
                                                when=move || !s.is_current
                                                fallback=|| view! { <span class="yc-subtle">"Active"</span> }
                                            >
                                                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                                    let sid = s.id;
                                                    api::spawn(async move {
                                                        if api::send_empty("DELETE", &format!("/api/auth/sessions/{sid}")).await.is_ok() {
                                                            set_sessions.update(|l| l.retain(|x| x.id != sid));
                                                            auth.show_toast("Session revoked.");
                                                        }
                                                    });
                                                }>"Revoke"</button>
                                            </Show>
                                        </li>
                                    </For>
                                </ul>
                            </Show>
                        </div>

                        <p class="yc-subtle yc-mt-3">
                            "Every database query is strictly scoped to your authenticated account ID. Secrets and session tokens are never exposed to browser scripts."
                        </p>
                    </div>
                </Card>

                </div>
                <div style:display=move || if active_section.get() == "companion" { "block" } else { "none" }>
                {
                    let companion_char = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_character").ok().flatten())
                                .unwrap_or_else(|| "sprout".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "sprout".to_string()
                        }
                    });
                    let companion_enabled = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_enabled").ok().flatten())
                                .map(|v| v != "false")
                                .unwrap_or(true)
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            true
                        }
                    });
                    let companion_interval = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_interval").ok().flatten())
                                .unwrap_or_else(|| "30".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "30".to_string()
                        }
                    });
                    let companion_entrance = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_entrance").ok().flatten())
                                .unwrap_or_else(|| "walk_left".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "walk_left".to_string()
                        }
                    });
                    let custom_img_url = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_custom_img").ok().flatten())
                                .filter(|v| !v.is_empty())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            None::<String>
                        }
                    });
                    let custom_name = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_custom_name").ok().flatten())
                                .filter(|v| !v.trim().is_empty())
                                .unwrap_or_else(|| "Custom".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "Custom".to_string()
                        }
                    });
                    let default_path = [(12_i32,78_i32),(48_i32,34_i32)];
                    #[cfg(feature = "hydrate")]
                    let [start,mid] = crate::companion_store::storage()
                        .and_then(|s| s.get_item("yc_wellness_custom_path").ok().flatten())
                        .and_then(|s| crate::auto_rig::path_points(&s))
                        .unwrap_or(default_path);
                    #[cfg(not(feature = "hydrate"))]
                    let [start,mid] = default_path;
                    let path_start = RwSignal::new(start);
                    let path_mid = RwSignal::new(mid);
                    let path_step = RwSignal::new(0_u8); // 0 = set start, 1 = set mid curve
                    let just_uploaded = RwSignal::new(false);
                    #[cfg(feature = "hydrate")]
                    let upload_generation = RwSignal::new(0u64);
                    let studio_playing = RwSignal::new(true);
                    let studio_3d = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_3d").ok().flatten())
                                .unwrap_or_else(|| "tilt".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "tilt".to_string()
                        }
                    });
                    let studio_speed = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_speed").ok().flatten())
                                .unwrap_or_else(|| "1.0".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "1.0".to_string()
                        }
                    });
                    let studio_scale = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_scale").ok().flatten())
                                .unwrap_or_else(|| "1.0".to_string())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            "1.0".to_string()
                        }
                    });
                    let preset_name = RwSignal::new(String::new());
                    let auto_rig_joints = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_autorig_v1").ok().flatten())
                                .and_then(|raw| serde_json::from_str::<crate::auto_rig::RigJoints>(&raw).ok())
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            None::<crate::auto_rig::RigJoints>
                        }
                    });
                    let rig_action = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            let raw = crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_rig_action").ok().flatten())
                                .unwrap_or_else(|| "walk".to_string());
                            crate::auto_rig::RigAction::from_str_lossy(&raw)
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            crate::auto_rig::RigAction::Walk
                        }
                    });
                    let rig_enabled = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_autorig_on").ok().flatten())
                                .map(|v| v != "0")
                                .unwrap_or(true)
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            true
                        }
                    });
                    let rig_show_pins = RwSignal::new(true);
                    let rig_canvas_ref = NodeRef::<leptos::html::Canvas>::new();
                    let run_auto_rig = move |data_url: String, announce: bool| {
                        #[cfg(feature = "hydrate")]
                        {
                            let is_gif = data_url.starts_with("data:image/gif");
                            if is_gif {
                                auto_rig_joints.set(None);
                                return;
                            }
                            let epoch = crate::vault_store::epoch();
                            let generation = upload_generation.get_untracked();
                            crate::auto_rig::analyze_image_data_url(data_url, move |detected| {
                                if epoch != crate::vault_store::epoch() || upload_generation.try_get_untracked() != Some(generation) {
                                    return;
                                }
                                if let Some(rig) = detected {
                                    let top_action = crate::auto_rig::suggested_actions(&rig)
                                        .first()
                                        .map(|(a, _)| *a)
                                        .unwrap_or(crate::auto_rig::RigAction::Idle);
                                    let summary = rig.summary.clone();
                                    auto_rig_joints.set(Some(rig.clone()));
                                    rig_action.set(top_action);
                                    if let Some(s) = crate::companion_store::storage() {
                                        if let Ok(json) = serde_json::to_string(&rig) {
                                            let _ = s.set_item("yc_wellness_autorig_v1", &json);
                                        }
                                        let _ = s.set_item("yc_wellness_rig_action", top_action.as_str());
                                    }
                                    if announce {
                                        auth.show_toast(summary);
                                    }
                                } else if announce {
                                    auth.show_toast("Could not detect a clear silhouette — try a transparent or solid-background PNG.");
                                }
                            });
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            let _ = (data_url, announce);
                        }
                    };
                    #[cfg(feature = "hydrate")]
                    Effect::new(move |_| {
                        if let Some(url) = custom_img_url.get() {
                            if !just_uploaded.get_untracked() && auto_rig_joints.get_untracked().is_none() && !url.starts_with("data:image/gif") {
                                run_auto_rig(url, false);
                            }
                        }
                    });
                    #[cfg(feature = "hydrate")]
                    {
                        let img_cache = StoredValue::new_local(Option::<(String, web_sys::HtmlImageElement)>::None);
                        let phase_val = StoredValue::new_local(0.0_f64);
                        Effect::new(move |_| {
                            let url_opt = custom_img_url.get();
                            if let Some(url) = url_opt {
                                let needs_load = img_cache
                                    .try_get_value()
                                    .flatten()
                                    .map(|(u, _)| u != url)
                                    .unwrap_or(true);
                                if needs_load {
                                    if let Ok(el) = web_sys::HtmlImageElement::new() {
                                        el.set_src(&url);
                                        img_cache.set_value(Some((url, el)));
                                    }
                                }
                            } else {
                                img_cache.set_value(None);
                            }
                        });
                        Effect::new(move |_| {
                            let _active = (
                                companion_char.get(),
                                rig_enabled.get(),
                                rig_action.get(),
                                rig_show_pins.get(),
                                studio_playing.get(),
                                studio_speed.get(),
                                auto_rig_joints.get(),
                            );
                            let handle = set_interval_with_handle(
                                move || {
                                    let Some(canvas) = rig_canvas_ref.get_untracked() else {
                                        return;
                                    };
                                    if companion_char.get_untracked() != "custom" || !rig_enabled.get_untracked() {
                                        return;
                                    }
                                    let Some(rig) = auto_rig_joints.get_untracked() else {
                                        return;
                                    };
                                    let Some((_, img)) = img_cache.try_get_value().flatten() else {
                                        return;
                                    };
                                    if !img.complete() || img.natural_width() == 0 {
                                        return;
                                    }
                                    let spd = studio_speed
                                        .get_untracked()
                                        .parse::<f64>()
                                        .unwrap_or(1.0)
                                        .clamp(0.4, 2.5);
                                    let p = phase_val.try_get_value().unwrap_or(0.0);
                                    if studio_playing.get_untracked() {
                                        let next = (p + 0.085 * spd) % std::f64::consts::TAU;
                                        phase_val.set_value(next);
                                    }
                                    crate::auto_rig::render_rigged_frame(
                                        &canvas,
                                        &img,
                                        &rig,
                                        rig_action.get_untracked(),
                                        phase_val.try_get_value().unwrap_or(0.0),
                                        rig_show_pins.get_untracked(),
                                    );
                                },
                                std::time::Duration::from_millis(33),
                            );
                            on_cleanup(move || {
                                if let Ok(h) = handle {
                                    h.clear();
                                }
                            });
                        });
                    }
                    let saved_presets = RwSignal::new({
                        #[cfg(feature = "hydrate")]
                        {
                            crate::companion_store::storage()
                                .and_then(|s| s.get_item("yc_wellness_studio_presets_v1").ok().flatten())
                                .and_then(|raw| serde_json::from_str::<Vec<(String, String, String, String, String, String)>>(&raw).ok())
                                .unwrap_or_default()
                        }
                        #[cfg(not(feature = "hydrate"))]
                        {
                            Vec::<(String, String, String, String, String, String)>::new()
                        }
                    });
                    let entrances: [(&'static str, &'static str, &'static str); 6] = [
                        ("walk_left", "Walk from left", "Walks in across the screen, stops, and notifies"),
                        ("drop_top", "Drop from top", "Drops smoothly from top edge with a soft bounce"),
                        ("hop_right", "Hop from right", "Hops in playfully from the right side"),
                        ("float", "Float gently", "Calm rise up from the bottom corner"),
                        ("pop", "Zoom & pop", "Crisp playful pop-in with slight tilt"),
                        ("custom_path", "Freehand path", "Follows the exact path you place below"),
                    ];
                    let characters: [(&'static str, &'static str, &'static str); 8] = [
                        ("sprout", "Sprout", "Calm botanical buddy"),
                        ("rabbit", "Rabbit", "Gentle hopping check-ins"),
                        ("lion", "Lion", "Warm steady encouragement"),
                        ("tiger", "Tiger", "Focused active reminders"),
                        ("elephant", "Elephant", "Mindful breathing & water"),
                        ("panda", "Panda", "Relaxed quiet breaks"),
                        ("fox", "Fox", "Alert playful focus nudges"),
                        ("owl", "Owl", "Quiet evening & eye rest"),
                    ];
                    view! {
                        <Card>
                            <div id="companion" class="yc-settings-section">
                                <div class="yc-row-between" style="flex-wrap:wrap;gap:10px">
                                    <div>
                                        <h2>"Companion & Reminder Animations"</h2>
                                        <p class="yc-subtle yc-mt-1">"Pick a built-in companion or upload your own private image/GIF/SVG, then choose how it enters the screen before notifying."</p>
                                    </div>
                                    <button
                                        type="button"
                                        class="yc-btn yc-btn-sm yc-btn-primary"
                                        on:click=move |_| {
                                            #[cfg(feature = "hydrate")]
                                            if let Some(s) = crate::companion_store::storage() {
                                                let _ = s.set_item("yc_wellness_character", &companion_char.get_untracked());
                                                let _ = s.set_item("yc_wellness_entrance", &companion_entrance.get_untracked());
                                                let _ = s.set_item("yc_wellness_preview", "1");
                                            }
                                            auth.show_toast("Previewing companion entrance...");
                                        }
                                    >"Preview reminder"</button>
                                </div>

                                <div class="yc-eyebrow yc-mt-3">"Select character"</div>
                                <div class="yc-companion-picker yc-mt-1">
                                    {characters.into_iter().map(|(id, name, desc)| {
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if companion_char.get() == id { "yc-char-card active" } else { "yc-char-card" }
                                                data-char=id
                                                aria-pressed=move || (companion_char.get() == id).to_string()
                                                on:click=move |_| {
                                                    let default_entrance = match id {
                                                        "sprout" => "float",
                                                        "rabbit" => "hop_right",
                                                        "lion" => "pop",
                                                        "panda" | "owl" => "drop_top",
                                                        _ => "walk_left",
                                                    };
                                                    companion_char.set(id.to_string());
                                                    companion_entrance.set(default_entrance.to_string());
                                                    #[cfg(feature = "hydrate")]
                                                    if let Some(s) = crate::companion_store::storage() {
                                                        let _ = s.set_item("yc_wellness_character", id);
                                                        let _ = s.set_item("yc_wellness_entrance", default_entrance);
                                                    }
                                                    auth.show_toast(format!("{name} selected for reminders."));
                                                }
                                            >
                                                <div class="yc-char-avatar">
                                                    {crate::components::companion_avatar_svg(id)}
                                                </div>
                                                <div class="yc-char-meta">
                                                    <strong>{name}</strong>
                                                    <span class="yc-subtle">{desc}</span>
                                                </div>
                                            </button>
                                        }
                                    }).collect_view()}

                                    <label
                                        class=move || if companion_char.get() == "custom" { "yc-char-card active" } else { "yc-char-card" }
                                        data-char="custom"
                                        style="cursor:pointer"
                                    >
                                        <div class="yc-char-avatar">
                                            {move || match custom_img_url.get() {
                                                Some(url) => view! { <img src=url alt="Custom companion" class="yc-companion-custom-img"/> }.into_any(),
                                                None => view! {
                                                    <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                                        <path d="M12 5v14M5 12h14"/>
                                                    </svg>
                                                }.into_any(),
                                            }}
                                        </div>
                                        <div class="yc-char-meta">
                                            <strong>{move || if custom_img_url.get().is_some() { custom_name.get() } else { "Add custom".to_string() }}</strong>
                                            <span class="yc-subtle">{move || if custom_img_url.get().is_some() { "Click to replace image" } else { "Upload image / GIF" }}</span>
                                        </div>
                                        <input
                                            type="file"
                                            accept="image/png,image/jpeg,image/webp,image/gif,image/svg+xml"
                                            style="display:none"
                                            on:change=move |_ev: leptos::ev::Event| {
                                                #[cfg(feature = "hydrate")]
                                                {
                                                    use wasm_bindgen::JsCast;
                                                    let Some(input) = _ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return; };
                                                    let Some(files) = input.files() else { return; };
                                                    let Some(file) = files.get(0) else { return; };
                                                    if file.size() > 1_572_864.0 {
                                                        auth.show_toast("Please choose an image smaller than 1.5 MB.");
                                                        return;
                                                    }
                                                    let file_name = file.name();
                                                    let clean_name = file_name
                                                        .rsplit_once('.')
                                                        .map(|(stem, _)| stem)
                                                        .unwrap_or(&file_name)
                                                        .chars()
                                                        .take(24)
                                                        .collect::<String>();
                                                    let Ok(reader) = web_sys::FileReader::new() else { return; };
                                                    let epoch = crate::vault_store::epoch();
                                                    let generation = upload_generation.get_untracked().wrapping_add(1);
                                                    upload_generation.set(generation);
                                                    let reader_clone = reader.clone();
                                                    let onload = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                                                        if epoch != crate::vault_store::epoch() || upload_generation.try_get_untracked() != Some(generation) {
                                                            return;
                                                        }
                                                        if let Ok(res) = reader_clone.result() {
                                                            if let Some(data_url) = res.as_string() {
                                                                if let Some(s) = crate::companion_store::storage() {
                                                                    if s.set_item("yc_wellness_custom_img", &data_url).is_ok() {
                                                                        let _ = s.remove_item("yc_wellness_autorig_v1");
                                                                        auto_rig_joints.set(None);
                                                                        if !clean_name.is_empty() {
                                                                            custom_name.set(clean_name.clone());
                                                                        }
                                                                        custom_img_url.set(Some(data_url.clone()));
                                                                        companion_char.set("custom".to_string());
                                                                        let _ = s.set_item("yc_wellness_character", "custom");
                                                                        let _ = s.set_item("yc_wellness_custom_name", &custom_name.get_untracked());
                                                                        just_uploaded.set(true);
                                                                        if let Some(el) = web_sys::window()
                                                                            .and_then(|w| w.document())
                                                                            .and_then(|d| d.get_element_by_id("yc-entrance-picker"))
                                                                        {
                                                                            el.scroll_into_view();
                                                                        }
                                                                        auth.show_toast("Image loaded! Analyzing limbs automatically...");
                                                                        run_auto_rig(data_url, true);
                                                                    } else {
                                                                        auth.show_toast("Image too large for browser storage — try a smaller file.");
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    });
                                                    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
                                                    let _ = reader.read_as_data_url(&file);
                                                    onload.forget();
                                                }
                                            }
                                        />
                                    </label>
                                </div>

                                <Show when=move || just_uploaded.get()>
                                    <div class="yc-custom-upload-box yc-mt-3" style="border-color:var(--yc-accent);background:var(--yc-accent-soft)">
                                        <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
                                            <div>
                                                <strong style="font-size:0.9rem">{move || format!("{} is ready!", custom_name.get())}</strong>
                                                <p class="yc-subtle" style="font-size:0.8rem">"Pick how it enters the screen below, then click Preview to watch it move."</p>
                                            </div>
                                            <button
                                                type="button"
                                                class="yc-btn yc-btn-sm yc-btn-primary"
                                                on:click=move |_| {
                                                    #[cfg(feature = "hydrate")]
                                                    if let Some(s) = crate::companion_store::storage() {
                                                        let _ = s.set_item("yc_wellness_character", "custom");
                                                        let _ = s.set_item("yc_wellness_entrance", &companion_entrance.get_untracked());
                                                        let _ = s.set_item("yc_wellness_preview", "1");
                                                    }
                                                }
                                            >"Preview now"</button>
                                        </div>
                                    </div>
                                </Show>

                                <div id="yc-entrance-picker" class="yc-eyebrow yc-mt-3">"Screen entrance animation"</div>
                                <div class="yc-companion-picker yc-mt-1">
                                    {entrances.into_iter().map(|(id, name, desc)| {
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if companion_entrance.get() == id { "yc-char-card active" } else { "yc-char-card" }
                                                aria-pressed=move || (companion_entrance.get() == id).to_string()
                                                on:click=move |_| {
                                                    companion_entrance.set(id.to_string());
                                                    #[cfg(feature = "hydrate")]
                                                    if let Some(s) = crate::companion_store::storage() {
                                                        let _ = s.set_item("yc_wellness_entrance", id);
                                                    }
                                                    auth.show_toast(format!("Entrance set to {name}."));
                                                }
                                            >
                                                <div class="yc-char-meta">
                                                    <strong>{name}</strong>
                                                    <span class="yc-subtle">{desc}</span>
                                                </div>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>

                                <Show when=move || companion_entrance.get() == "custom_path">
                                    <div class="yc-custom-upload-box yc-mt-3">
                                        <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
                                            <div>
                                                <strong style="font-size:0.9rem">"Freehand Screen Path Designer"</strong>
                                                <p class="yc-subtle" style="font-size:0.78rem">
                                                    {move || if path_step.get() == 0 {
                                                        "Tap anywhere on the pad to place START, then tap again for the CURVE peak."
                                                    } else {
                                                        "Now tap where the curve should bend (companion lands at bottom-right)."
                                                    }}
                                                </p>
                                            </div>
                                            <div class="yc-row" style="gap:6px;flex-wrap:wrap">
                                                <button
                                                    type="button"
                                                    class="yc-btn yc-btn-sm yc-btn-primary"
                                                    on:click=move |_| {
                                                        #[cfg(feature = "hydrate")]
                                                        if let Some(s) = crate::companion_store::storage() {
                                                            let (sx, sy) = path_start.get_untracked();
                                                            let (mx, my) = path_mid.get_untracked();
                                                            let raw = format!("{}vw,{}vh|{}vw,{}vh", sx - 88, sy - 86, mx - 88, my - 86);
                                                            let _ = s.set_item("yc_wellness_custom_path", &raw);
                                                            let _ = s.set_item("yc_wellness_entrance", "custom_path");
                                                            let _ = s.set_item("yc_wellness_preview", "1");
                                                        }
                                                        auth.show_toast("Playing your custom path across the screen...");
                                                    }
                                                >"Preview on screen"</button>
                                                <button
                                                    type="button"
                                                    class="yc-btn yc-btn-sm yc-btn-ghost"
                                                    on:click=move |_| {
                                                        path_start.set((12, 78));
                                                        path_mid.set((48, 34));
                                                        path_step.set(0);
                                                        #[cfg(feature = "hydrate")]
                                                        if let Some(s) = crate::companion_store::storage() {
                                                            let _ = s.set_item("yc_wellness_custom_path", "-76vw,-8vh|-40vw,-52vh");
                                                        }
                                                    }
                                                >"Reset path"</button>
                                            </div>
                                        </div>
                                        <div class="yc-fin-chips yc-mt-2" role="group" aria-label="Quick path presets">
                                            {[
                                                ("Gentle arc", (12_i32, 78_i32), (48_i32, 34_i32)),
                                                ("Top swoop", (14_i32, 14_i32), (58_i32, 22_i32)),
                                                ("Wave bounce", (8_i32, 62_i32), (44_i32, 18_i32)),
                                                ("Corner peek", (82_i32, 16_i32), (92_i32, 52_i32)),
                                                ("Ground walk", (8_i32, 86_i32), (48_i32, 86_i32)),
                                            ].into_iter().map(|(label, s_pt, m_pt)| view! {
                                                <button
                                                    type="button"
                                                    class="yc-fin-chip"
                                                    on:click=move |_| {
                                                        path_start.set(s_pt);
                                                        path_mid.set(m_pt);
                                                        path_step.set(0);
                                                        #[cfg(feature = "hydrate")]
                                                        if let Some(s) = crate::companion_store::storage() {
                                                            let raw = format!("{}vw,{}vh|{}vw,{}vh", s_pt.0 - 88, s_pt.1 - 86, m_pt.0 - 88, m_pt.1 - 86);
                                                            let _ = s.set_item("yc_wellness_custom_path", &raw);
                                                            let _ = s.set_item("yc_wellness_entrance", "custom_path");
                                                        }
                                                    }
                                                >{label}</button>
                                            }).collect_view()}
                                        </div>
                                        <div
                                            class="yc-path-pad yc-mt-2"
                                            style="touch-action:none"
                                            role="application"
                                            aria-label="Drag or click to draw companion start and curve point"
                                            on:pointerdown=move |_ev: leptos::ev::PointerEvent| {
                                                #[cfg(feature = "hydrate")]
                                                {
                                                    use wasm_bindgen::JsCast;
                                                    let Some(el) = _ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return; };
                                                    let rect = el.get_bounding_client_rect();
                                                    let px = (((_ev.client_x() as f64 - rect.left()) / rect.width().max(1.0)) * 100.0).round().clamp(4.0, 96.0) as i32;
                                                    let py = (((_ev.client_y() as f64 - rect.top()) / rect.height().max(1.0)) * 100.0).round().clamp(6.0, 94.0) as i32;
                                                    path_start.set((px, py));
                                                    path_step.set(1);
                                                }
                                            }
                                            on:pointermove=move |_ev: leptos::ev::PointerEvent| {
                                                #[cfg(feature = "hydrate")]
                                                {
                                                    if _ev.buttons() == 0 && _ev.pointer_type() == "mouse" {
                                                        return;
                                                    }
                                                    if path_step.get_untracked() != 1 {
                                                        return;
                                                    }
                                                    use wasm_bindgen::JsCast;
                                                    let Some(el) = _ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return; };
                                                    let rect = el.get_bounding_client_rect();
                                                    let px = (((_ev.client_x() as f64 - rect.left()) / rect.width().max(1.0)) * 100.0).round().clamp(4.0, 96.0) as i32;
                                                    let py = (((_ev.client_y() as f64 - rect.top()) / rect.height().max(1.0)) * 100.0).round().clamp(6.0, 94.0) as i32;
                                                    path_mid.set((px, py));
                                                }
                                            }
                                            on:pointerup=move |_ev: leptos::ev::PointerEvent| {
                                                #[cfg(feature = "hydrate")]
                                                {
                                                    path_step.set(0);
                                                    let (sx, sy) = path_start.get_untracked();
                                                    let (mx, my) = path_mid.get_untracked();
                                                    let raw = format!("{}vw,{}vh|{}vw,{}vh", sx - 88, sy - 86, mx - 88, my - 86);
                                                    if let Some(s) = crate::companion_store::storage() {
                                                        let _ = s.set_item("yc_wellness_custom_path", &raw);
                                                        let _ = s.set_item("yc_wellness_entrance", "custom_path");
                                                    }
                                                }
                                            }
                                        >
                                            <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="yc-path-svg">
                                                <path
                                                    id="yc-preview-curve"
                                                    d=move || {
                                                        let (sx, sy) = path_start.get();
                                                        let (mx, my) = path_mid.get();
                                                        format!("M {sx} {sy} Q {mx} {my} 88 86")
                                                    }
                                                    fill="none"
                                                    stroke="var(--yc-accent)"
                                                    stroke-width="1.8"
                                                    stroke-dasharray="3 2"
                                                />
                                                <circle cx=move || path_start.get().0 cy=move || path_start.get().1 r="3.4" fill="var(--yc-accent)"/>
                                                <circle cx=move || path_mid.get().0 cy=move || path_mid.get().1 r="2.8" fill="var(--yc-ink-muted)"/>
                                                <circle cx="88" cy="86" r="3.4" fill="var(--yc-ink)"/>
                                                <circle r="4.2" fill="var(--yc-accent)" opacity="0.88">
                                                    <animateMotion
                                                        dur="2.4s"
                                                        repeatCount="indefinite"
                                                        path=move || {
                                                            let (sx, sy) = path_start.get();
                                                            let (mx, my) = path_mid.get();
                                                            format!("M {sx} {sy} Q {mx} {my} 88 86")
                                                        }
                                                    />
                                                </circle>
                                            </svg>
                                        </div>
                                        <p class="yc-subtle yc-num yc-mt-1" style="font-size:0.74rem">
                                            {move || {
                                                let (sx, sy) = path_start.get();
                                                let (mx, my) = path_mid.get();
                                                format!("Start ({sx}%, {sy}%) → Curve ({mx}%, {my}%) → End (88%, 86%)")
                                            }}
                                        </p>
                                    </div>
                                </Show>

                                <div class="yc-studio-box yc-mt-3">
                                    <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
                                        <div>
                                            <div class="yc-eyebrow">"Animation Studio"</div>
                                            <h3 class="yc-mt-1">"Design & Save 3D Companion Animations"</h3>
                                            <p class="yc-subtle" style="font-size:0.8rem">"Customize 3D motion, speed, and size for your active companion — saved presets stay private in your browser."</p>
                                        </div>
                                        <button
                                            type="button"
                                            class="yc-btn yc-btn-sm yc-btn-primary"
                                            on:click=move |_| {
                                                #[cfg(feature = "hydrate")]
                                                if let Some(s) = crate::companion_store::storage() {
                                                    let _ = s.set_item("yc_wellness_character", &companion_char.get_untracked());
                                                    let _ = s.set_item("yc_wellness_entrance", &companion_entrance.get_untracked());
                                                    let _ = s.set_item("yc_wellness_3d", &studio_3d.get_untracked());
                                                    let _ = s.set_item("yc_wellness_speed", &studio_speed.get_untracked());
                                                    let _ = s.set_item("yc_wellness_scale", &studio_scale.get_untracked());
                                                    let _ = s.set_item("yc_wellness_preview", "1");
                                                }
                                                auth.show_toast("Playing live studio preview...");
                                            }
                                        >"Test on screen"</button>
                                    </div>

                                    <div class="yc-studio-layout yc-mt-2">
                                        <div class="yc-studio-stage" data-playing=move || studio_playing.get().to_string() data-3d=move || studio_3d.get() style=move || format!(
                                            "--yc-anim-speed:{}s;--yc-anim-scale:{};",
                                            2.0 / studio_speed.get().parse::<f32>().unwrap_or(1.0).clamp(0.4, 2.5),
                                            studio_scale.get().parse::<f32>().unwrap_or(1.0).clamp(0.75, 1.5),
                                        )>
                                            <div class="yc-studio-actor">
                                                {move || {
                                                    if companion_char.get() == "custom" {
                                                        if rig_enabled.get() && auto_rig_joints.get().is_some() {
                                                            return view! {
                                                                <canvas
                                                                    node_ref=rig_canvas_ref
                                                                    width="180"
                                                                    height="180"
                                                                    class="yc-autorig-canvas"
                                                                    aria-label="Auto-rigged companion limb animation preview"
                                                                ></canvas>
                                                            }.into_any();
                                                        }
                                                        if let Some(url) = custom_img_url.get() {
                                                            return view! { <img src=url alt="Studio preview" class="yc-companion-custom-img"/> }.into_any();
                                                        }
                                                    }
                                                    crate::components::companion_avatar_svg(&companion_char.get()).into_any()
                                                }}
                                            </div>
                                            <button
                                                type="button"
                                                class="yc-btn yc-btn-sm yc-btn-ghost"
                                                style="font-size:0.74rem;padding:2px 10px"
                                                on:click=move |_| studio_playing.update(|p| *p = !*p)
                                            >{move || if studio_playing.get() { "Pause" } else { "Play" }}</button>
                                        </div>

                                        <div class="yc-stack" style="gap:12px;min-width:0">
                                            <Show when=move || companion_char.get() == "custom" && custom_img_url.get().is_some()>
                                                <div class="yc-autorig-panel">
                                                    <div class="yc-row-between" style="flex-wrap:wrap;gap:6px">
                                                        <div class="yc-eyebrow">"Auto-Rig Limb Engine (Local)"</div>
                                                        <div class="yc-row" style="gap:6px;flex-wrap:wrap">
                                                            <label class="yc-subtle" style="display:flex;align-items:center;gap:4px;font-size:0.76rem">
                                                                <input
                                                                    type="checkbox"
                                                                    prop:checked=rig_enabled
                                                                    on:change=move |ev| {
                                                                        let checked = event_target_checked(&ev);
                                                                        rig_enabled.set(checked);
                                                                        #[cfg(feature = "hydrate")]
                                                                        if let Some(s) = crate::companion_store::storage() {
                                                                            let _ = s.set_item("yc_wellness_autorig_on", if checked { "1" } else { "0" });
                                                                        }
                                                                    }
                                                                />
                                                                "Limb rig"
                                                            </label>
                                                            <label class="yc-subtle" style="display:flex;align-items:center;gap:4px;font-size:0.76rem">
                                                                <input
                                                                    type="checkbox"
                                                                    prop:checked=rig_show_pins
                                                                    on:change=move |ev| rig_show_pins.set(event_target_checked(&ev))
                                                                />
                                                                "Show pins"
                                                            </label>
                                                            <button
                                                                type="button"
                                                                class="yc-btn yc-btn-sm yc-btn-ghost"
                                                                style="font-size:0.74rem;padding:2px 8px"
                                                                on:click=move |_| {
                                                                    if let Some(url) = custom_img_url.get_untracked() {
                                                                        run_auto_rig(url, true);
                                                                    }
                                                                }
                                                            >"Re-analyze PNG"</button>
                                                        </div>
                                                    </div>
                                                    {move || auto_rig_joints.get().map(|rig| {
                                                        let summary = rig.summary.clone();
                                                        let arch = rig.archetype.label();
                                                        let conf = rig.confidence.clone();
                                                        let bg_note = if rig.bg_keyed { " · flat background auto-removed" } else { "" };
                                                        let suggested_acts: Vec<crate::auto_rig::RigAction> =
                                                            crate::auto_rig::suggested_actions(&rig)
                                                                .into_iter()
                                                                .map(|(a, _)| a)
                                                                .collect();
                                                        view! {
                                                            <div class="yc-subtle yc-mt-1" style="font-size:0.78rem">
                                                                <strong>{arch}</strong>{format!(" ({conf} confidence{bg_note}) — {summary}")}
                                                            </div>
                                                            <div class="yc-eyebrow yc-mt-2">"Choose any action (you decide)"</div>
                                                            <div class="yc-fin-chips yc-mt-1">
                                                                {crate::auto_rig::RigAction::ALL.into_iter().map(|act| {
                                                                    let is_rec = suggested_acts.contains(&act);
                                                                    let lbl = if is_rec {
                                                                        format!("★ {}", act.label())
                                                                    } else {
                                                                        act.label().to_string()
                                                                    };
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class=move || if rig_action.get() == act { "yc-fin-chip active" } else { "yc-fin-chip" }
                                                                            on:click=move |_| {
                                                                                rig_action.set(act);
                                                                                #[cfg(feature = "hydrate")]
                                                                                if let Some(s) = crate::companion_store::storage() {
                                                                                    let _ = s.set_item("yc_wellness_rig_action", act.as_str());
                                                                                }
                                                                            }
                                                                        >{lbl}</button>
                                                                    }
                                                                }).collect_view()}
                                                            </div>
                                                            <div class="yc-row yc-mt-2" style="gap:6px;flex-wrap:wrap;align-items:center">
                                                                <span class="yc-eyebrow">"Speed"</span>
                                                                {[("Slow", "0.7"), ("Normal", "1.0"), ("Fast", "1.6")].into_iter().map(|(label, val)| view! {
                                                                    <button
                                                                        type="button"
                                                                        class=move || if studio_speed.get() == val { "yc-fin-chip active" } else { "yc-fin-chip" }
                                                                        on:click=move |_| {
                                                                            studio_speed.set(val.to_string());
                                                                            #[cfg(feature = "hydrate")]
                                                                            if let Some(s) = crate::companion_store::storage() {
                                                                                let _ = s.set_item("yc_wellness_speed", val);
                                                                            }
                                                                        }
                                                                    >{label}</button>
                                                                }).collect_view()}
                                                            </div>
                                                            <details class="yc-mt-2">
                                                                <summary style="font-size:0.78rem">"Fine-tune joint pins"</summary>
                                                                <div class="yc-cash-grid yc-mt-1">
                                                                    <label class="yc-field">
                                                                        <span>{format!("Neck split ({:.0}%)", rig.neck_y * 100.0)}</span>
                                                                        <input type="range" min="0.18" max="0.50" step="0.02"
                                                                            prop:value=move || format!("{:.2}", auto_rig_joints.get().map(|r| r.neck_y).unwrap_or(0.36))
                                                                            on:input=move |ev| {
                                                                                if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                                                    auto_rig_joints.update(|opt| {
                                                                                        if let Some(r) = opt {
                                                                                            r.neck_y = v;
                                                                                            r.shoulder_y = r.shoulder_y.max(v + 0.03);
                                                                                            #[cfg(feature = "hydrate")]
                                                                                            if let Some(s) = crate::companion_store::storage() {
                                                                                                if let Ok(json) = serde_json::to_string(r) { let _ = s.set_item("yc_wellness_autorig_v1", &json); }
                                                                                            }
                                                                                        }
                                                                                    });
                                                                                }
                                                                            }/>
                                                                    </label>
                                                                    <label class="yc-field">
                                                                        <span>{format!("Hip split ({:.0}%)", rig.hip_y * 100.0)}</span>
                                                                        <input type="range" min="0.52" max="0.86" step="0.02"
                                                                            prop:value=move || format!("{:.2}", auto_rig_joints.get().map(|r| r.hip_y).unwrap_or(0.72))
                                                                            on:input=move |ev| {
                                                                                if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                                                    auto_rig_joints.update(|opt| {
                                                                                        if let Some(r) = opt {
                                                                                            r.hip_y = v;
                                                                                            #[cfg(feature = "hydrate")]
                                                                                            if let Some(s) = crate::companion_store::storage() {
                                                                                                if let Ok(json) = serde_json::to_string(r) { let _ = s.set_item("yc_wellness_autorig_v1", &json); }
                                                                                            }
                                                                                        }
                                                                                    });
                                                                                }
                                                                            }/>
                                                                    </label>
                                                                    <label class="yc-field">
                                                                        <span>{format!("Arm spread ({:.0}%)", ((rig.arm_right_x - rig.arm_left_x) * 100.0))}</span>
                                                                        <input type="range" min="0.20" max="0.72" step="0.02"
                                                                            prop:value=move || format!("{:.2}", auto_rig_joints.get().map(|r| r.arm_right_x - r.arm_left_x).unwrap_or(0.44))
                                                                            on:input=move |ev| {
                                                                                if let Ok(spread) = event_target_value(&ev).parse::<f32>() {
                                                                                    auto_rig_joints.update(|opt| {
                                                                                        if let Some(r) = opt {
                                                                                            let half = (spread * 0.5).clamp(0.10, 0.36);
                                                                                            r.arm_left_x = (r.center_x - half).clamp(0.08, 0.44);
                                                                                            r.arm_right_x = (r.center_x + half).clamp(0.56, 0.92);
                                                                                            #[cfg(feature = "hydrate")]
                                                                                            if let Some(s) = crate::companion_store::storage() {
                                                                                                if let Ok(json) = serde_json::to_string(r) { let _ = s.set_item("yc_wellness_autorig_v1", &json); }
                                                                                            }
                                                                                        }
                                                                                    });
                                                                                }
                                                                            }/>
                                                                    </label>
                                                                    <label class="yc-subtle" style="display:flex;align-items:center;gap:6px;font-size:0.78rem">
                                                                        <input type="checkbox"
                                                                            prop:checked=move || auto_rig_joints.get().map(|r| r.has_arms).unwrap_or(true)
                                                                            on:change=move |ev| {
                                                                                let c = event_target_checked(&ev);
                                                                                auto_rig_joints.update(|opt| {
                                                                                    if let Some(r) = opt {
                                                                                        r.has_arms = c;
                                                                                        #[cfg(feature = "hydrate")]
                                                                                        if let Some(s) = crate::companion_store::storage() {
                                                                                            if let Ok(json) = serde_json::to_string(r) { let _ = s.set_item("yc_wellness_autorig_v1", &json); }
                                                                                        }
                                                                                    }
                                                                                });
                                                                            }/>
                                                                        "Animate arms / wings"
                                                                    </label>
                                                                    <label class="yc-subtle" style="display:flex;align-items:center;gap:6px;font-size:0.78rem">
                                                                        <input type="checkbox"
                                                                            prop:checked=move || auto_rig_joints.get().map(|r| r.has_legs).unwrap_or(true)
                                                                            on:change=move |ev| {
                                                                                let c = event_target_checked(&ev);
                                                                                auto_rig_joints.update(|opt| {
                                                                                    if let Some(r) = opt {
                                                                                        r.has_legs = c;
                                                                                        #[cfg(feature = "hydrate")]
                                                                                        if let Some(s) = crate::companion_store::storage() {
                                                                                            if let Ok(json) = serde_json::to_string(r) { let _ = s.set_item("yc_wellness_autorig_v1", &json); }
                                                                                        }
                                                                                    }
                                                                                });
                                                                            }/>
                                                                        "Animate legs"
                                                                    </label>
                                                                </div>
                                                            </details>
                                                        }
                                                    })}
                                                </div>
                                            </Show>
                                            <div>
                                                <div class="yc-eyebrow">"Suggested for your companion"</div>
                                                <div class="yc-fin-chips yc-mt-1">
                                                    {move || {
                                                        let name_lc = custom_name.get().to_ascii_lowercase();
                                                        let is_svg = custom_img_url.get().map(|u| u.starts_with("data:image/svg")).unwrap_or(false);
                                                        let is_gif = custom_img_url.get().map(|u| u.starts_with("data:image/gif") || u.starts_with("data:image/webp")).unwrap_or(false);
                                                        let suggestions: Vec<(&'static str, &'static str, &'static str, &'static str)> = if is_gif {
                                                            vec![
                                                                ("Smooth GIF Float", "float", "none", "1.0"),
                                                                ("Soft GIF Tilt", "float", "tilt", "0.8"),
                                                                ("Playful Pop", "pop", "tilt", "1.2"),
                                                            ]
                                                        } else if is_svg || name_lc.contains("vector") {
                                                            vec![
                                                                ("Crisp 3D Spin", "pop", "spin", "1.1"),
                                                                ("3D Flip Entrance", "drop_top", "flip", "1.0"),
                                                                ("Walk + Tilt", "walk_left", "tilt", "1.0"),
                                                            ]
                                                        } else if name_lc.contains("bird") || name_lc.contains("owl") || name_lc.contains("fly") {
                                                            vec![
                                                                ("Swoop Down", "drop_top", "sway", "0.9"),
                                                                ("Glide Tilt", "float", "tilt", "0.8"),
                                                                ("3D Hover", "pop", "spin", "0.7"),
                                                            ]
                                                        } else {
                                                            vec![
                                                                ("Walk + 3D Tilt", "walk_left", "tilt", "1.0"),
                                                                ("3D Coin Spin", "pop", "spin", "1.0"),
                                                                ("3D Flip Bounce", "drop_top", "flip", "1.1"),
                                                                ("Calm Sway", "float", "sway", "0.8"),
                                                            ]
                                                        };
                                                        suggestions.into_iter().map(|(label, ent, m3d, spd)| view! {
                                                            <button
                                                                type="button"
                                                                class="yc-fin-chip"
                                                                on:click=move |_| {
                                                                    companion_entrance.set(ent.to_string());
                                                                    studio_3d.set(m3d.to_string());
                                                                    studio_speed.set(spd.to_string());
                                                                    #[cfg(feature = "hydrate")]
                                                                    if let Some(s) = crate::companion_store::storage() {
                                                                        let _ = s.set_item("yc_wellness_entrance", ent);
                                                                        let _ = s.set_item("yc_wellness_3d", m3d);
                                                                        let _ = s.set_item("yc_wellness_speed", spd);
                                                                    }
                                                                    auth.show_toast(format!("Applied {label}."));
                                                                }
                                                            >{label}</button>
                                                        }).collect_view()
                                                    }}
                                                </div>
                                            </div>

                                            <div class="yc-cash-grid">
                                                <label class="yc-field">
                                                    <span>"3D motion style"</span>
                                                    <select
                                                        class="yc-select"
                                                        prop:value=studio_3d
                                                        on:change=move |ev| {
                                                            let v = event_target_value(&ev);
                                                            studio_3d.set(v.clone());
                                                            #[cfg(feature = "hydrate")]
                                                            if let Some(s) = crate::companion_store::storage() {
                                                                let _ = s.set_item("yc_wellness_3d", &v);
                                                            }
                                                        }
                                                    >
                                                        <option value="none">"None (2D flat)"</option>
                                                        <option value="tilt">"3D Perspective Tilt"</option>
                                                        <option value="spin">"3D Coin Spin"</option>
                                                        <option value="flip">"3D Card Flip"</option>
                                                        <option value="sway">"3D Gentle Sway"</option>
                                                        <option value="orbit">"3D Orbit Bounce"</option>
                                                    </select>
                                                </label>
                                                <label class="yc-field">
                                                    <span>{move || format!("Speed ({:.1}x)", studio_speed.get().parse::<f32>().unwrap_or(1.0))}</span>
                                                    <input
                                                        type="range"
                                                        min="0.5"
                                                        max="2.0"
                                                        step="0.1"
                                                        prop:value=studio_speed
                                                        on:input=move |ev| {
                                                            let v = event_target_value(&ev);
                                                            studio_speed.set(v.clone());
                                                            #[cfg(feature = "hydrate")]
                                                            if let Some(s) = crate::companion_store::storage() {
                                                                let _ = s.set_item("yc_wellness_speed", &v);
                                                            }
                                                        }
                                                    />
                                                </label>
                                                <label class="yc-field">
                                                    <span>{move || format!("Size ({:.1}x)", studio_scale.get().parse::<f32>().unwrap_or(1.0))}</span>
                                                    <input
                                                        type="range"
                                                        min="0.8"
                                                        max="1.4"
                                                        step="0.1"
                                                        prop:value=studio_scale
                                                        on:input=move |ev| {
                                                            let v = event_target_value(&ev);
                                                            studio_scale.set(v.clone());
                                                            #[cfg(feature = "hydrate")]
                                                            if let Some(s) = crate::companion_store::storage() {
                                                                let _ = s.set_item("yc_wellness_scale", &v);
                                                            }
                                                        }
                                                    />
                                                </label>
                                            </div>

                                            <div class="yc-row" style="gap:8px;flex-wrap:wrap">
                                                <input
                                                    type="text"
                                                    class="yc-input"
                                                    style="flex:1;min-width:150px"
                                                    maxlength="32"
                                                    placeholder="Preset name (e.g. Morning Spin)"
                                                    prop:value=preset_name
                                                    on:input=move |ev| preset_name.set(event_target_value(&ev))
                                                />
                                                <button
                                                    type="button"
                                                    class="yc-btn yc-btn-sm"
                                                    on:click=move |_| {
                                                        let n = preset_name.get_untracked().trim().to_string();
                                                        let label = if n.is_empty() { "Saved Preset".to_string() } else { n };
                                                        let entry = (
                                                            label.clone(),
                                                            companion_char.get_untracked(),
                                                            companion_entrance.get_untracked(),
                                                            studio_3d.get_untracked(),
                                                            studio_speed.get_untracked(),
                                                            studio_scale.get_untracked(),
                                                        );
                                                        saved_presets.update(|list| {
                                                            list.insert(0, entry);
                                                            list.truncate(12);
                                                            #[cfg(feature = "hydrate")]
                                                            if let Some(s) = crate::companion_store::storage() {
                                                                if let Ok(json) = serde_json::to_string(list) {
                                                                    let _ = s.set_item("yc_wellness_studio_presets_v1", &json);
                                                                }
                                                            }
                                                        });
                                                        preset_name.set(String::new());
                                                        auth.show_toast(format!("Saved animation “{label}”."));
                                                    }
                                                >"Save animation"</button>
                                            </div>
                                        </div>
                                    </div>

                                    <Show when=move || !saved_presets.get().is_empty()>
                                        <div class="yc-mt-3">
                                            <div class="yc-eyebrow">"Your saved animations"</div>
                                            <div class="yc-fin-chips yc-mt-1">
                                                {move || saved_presets.get().into_iter().enumerate().map(|(idx, (pname, ch, ent, m3d, spd, sc))| {
                                                    let ch_c = ch.clone();
                                                    let ent_c = ent.clone();
                                                    let m3d_c = m3d.clone();
                                                    let spd_c = spd.clone();
                                                    let sc_c = sc.clone();
                                                    let pn_c = pname.clone();
                                                    view! {
                                                        <span class="yc-preset-pill">
                                                            <button
                                                                type="button"
                                                                class="yc-preset-apply"
                                                                on:click=move |_| {
                                                                    companion_char.set(ch_c.clone());
                                                                    companion_entrance.set(ent_c.clone());
                                                                    studio_3d.set(m3d_c.clone());
                                                                    studio_speed.set(spd_c.clone());
                                                                    studio_scale.set(sc_c.clone());
                                                                    #[cfg(feature = "hydrate")]
                                                                    if let Some(s) = crate::companion_store::storage() {
                                                                        let _ = s.set_item("yc_wellness_character", &ch_c);
                                                                        let _ = s.set_item("yc_wellness_entrance", &ent_c);
                                                                        let _ = s.set_item("yc_wellness_3d", &m3d_c);
                                                                        let _ = s.set_item("yc_wellness_speed", &spd_c);
                                                                        let _ = s.set_item("yc_wellness_scale", &sc_c);
                                                                    }
                                                                    auth.show_toast(format!("Loaded “{pn_c}”."));
                                                                }
                                                            >{pname}</button>
                                                            <button
                                                                type="button"
                                                                class="yc-preset-del"
                                                                aria-label="Delete saved animation"
                                                                on:click=move |_| {
                                                                    saved_presets.update(|list| {
                                                                        if idx < list.len() {
                                                                            list.remove(idx);
                                                                        }
                                                                        #[cfg(feature = "hydrate")]
                                                                        if let Some(s) = crate::companion_store::storage() {
                                                                            if let Ok(json) = serde_json::to_string(list) {
                                                                                let _ = s.set_item("yc_wellness_studio_presets_v1", &json);
                                                                            }
                                                                        }
                                                                    });
                                                                }
                                                            >"×"</button>
                                                        </span>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        </div>
                                    </Show>
                                </div>

                                <div class="yc-cash-grid yc-mt-3">
                                    <div class="yc-field">
                                        <label for="companion-frequency">"Reminder frequency"</label>
                                        <select
                                            id="companion-frequency"
                                            class="yc-select"
                                            on:change=move |ev| {
                                                let val = event_target_value(&ev);
                                                companion_interval.set(val.clone());
                                                #[cfg(feature = "hydrate")]
                                                if let Some(s) = crate::companion_store::storage() {
                                                    let _ = s.set_item("yc_wellness_interval", &val);
                                                }
                                                auth.show_toast("Reminder interval updated.");
                                            }
                                        >
                                            {["15","30","45","60","90","120"].into_iter().map(|minutes|view!{
                                                <option value=minutes selected=move ||companion_interval.get()==minutes>
                                                    {if minutes=="120" {"Every 2 hours".to_string()} else {format!("Every {minutes} minutes")}}
                                                </option>
                                            }).collect_view()}
                                        </select>
                                    </div>
                                    <div class="yc-field" style="justify-content:center">
                                        <label style="display:inline-flex;align-items:center;gap:8px;cursor:pointer;margin-top:16px">
                                            <input
                                                type="checkbox"
                                                prop:checked=companion_enabled
                                                on:change=move |ev| {
                                                    let checked = event_target_checked(&ev);
                                                    companion_enabled.set(checked);
                                                    #[cfg(feature = "hydrate")]
                                                    if let Some(s) = crate::companion_store::storage() {
                                                        let _ = s.set_item("yc_wellness_enabled", if checked { "true" } else { "false" });
                                                    }
                                                    auth.show_toast(if checked { "Companion reminders enabled." } else { "Companion reminders paused." });
                                                }
                                            />
                                            <span>"Show scheduled reminder popups"</span>
                                        </label>
                                    </div>
                                </div>
                                <p class="yc-subtle yc-mt-3" style="font-size:0.8rem;line-height:1.5">
                                    <Show when=api::local_mode fallback=||view!{
                                        "Your local custom poses folder (" <code>"desktop/src/animations/custom/"</code> ") stays private on your computer and is loaded automatically by the Windows desktop companion app — it is not uploaded to the web app."
                                    }>"These preferences stay in your browser vault. The Windows desktop companion cannot connect to this vault."</Show>
                                </p>
                            </div>
                        </Card>
                    }
                }
                </div>

                <div style:display=move || if active_section.get() == "account" { "block" } else { "none" }>
                {
                    let confirm_delete = RwSignal::new(false);
                    view! {
                        <Card>
                            <div id="account" class="yc-settings-section">
                                <crate::vault_panel::LocalVaultPanel/>
                                <h2>"Data & Account"</h2>
                                <p class="yc-subtle yc-mt-1">"Own your data completely: export a full portable copy, clear browser cache, or permanently remove your account."</p>

                                <Show when=move || !api::local_mode()>
                                <div class="yc-eyebrow yc-mt-3">"Portable export"</div>
                                <p class="yc-subtle yc-mt-1">"Downloads all tasks, habits, goals, finances, health logs, journal entries, and intelligence history as JSON."</p>
                                <div class="yc-row yc-mt-2">
                                    <a href="/api/account/export" class="yc-btn yc-btn-sm yc-btn-primary" download="yearcraft-export.json">"Export data (JSON)"</a>
                                </div>
                                </Show>

                                <div class="yc-eyebrow yc-mt-3">"Browser cache"</div>
                                <p class="yc-subtle yc-mt-1">"Clears cached weather, local artwork visibility fallback, and custom goal drafts stored in this browser. Your PostgreSQL account data stays untouched."</p>
                                <div class="yc-row yc-mt-2">
                                    <button
                                        type="button"
                                        class="yc-btn yc-btn-sm"
                                        on:click=move |_| {
                                            #[cfg(feature = "hydrate")]
                                            if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                                                let _ = s.remove_item("yc_env_prefs_v1");
                                                let _ = s.remove_item("yc_weather_cache_v1");
                                                let _ = s.remove_item("yc_custom_targets_v1");
                                            }
                                            auth.show_toast("Local browser cache cleared.");
                                        }
                                    >"Clear local cache"</button>
                                </div>

                                <div class="yc-eyebrow yc-mt-3" style="color:var(--yc-danger)">"Danger zone"</div>
                                <p class="yc-subtle yc-mt-1">"Permanently deletes your account, sessions, and every saved record. This action cannot be undone."</p>
                                <div class="yc-row yc-mt-2" style="gap:8px;flex-wrap:wrap">
                                    <Show
                                        when=move || confirm_delete.get()
                                        fallback=move || view! {
                                            <button
                                                type="button"
                                                class="yc-btn yc-btn-sm"
                                                style="color:var(--yc-danger);border-color:rgba(180,60,50,0.35)"
                                                on:click=move |_| confirm_delete.set(true)
                                            >"Delete account"</button>
                                        }
                                    >
                                        <button
                                            type="button"
                                            class="yc-btn yc-btn-sm"
                                            style="background:var(--yc-danger);border-color:var(--yc-danger);color:#fff"
                                            on:click=move |_| {
                                                api::spawn(async move {
                                                    match api::send_empty("DELETE", "/api/account").await {
                                                        Ok(_) => {
                                                            confirm_delete.set(false);
                                                            auth.user_id.set(None);
                                                            auth.display_name.set(String::new());
                                                            auth.show_toast("Your account has been permanently deleted.");
                                                        }
                                                        Err(e) => auth.show_toast(e),
                                                    }
                                                });
                                            }
                                        >"Confirm permanent deletion"</button>
                                        <button
                                            type="button"
                                            class="yc-btn yc-btn-sm yc-btn-ghost"
                                            on:click=move |_| confirm_delete.set(false)
                                        >"Cancel"</button>
                                    </Show>
                                </div>
                            </div>
                        </Card>
                    }
                }
                </div>
            </div>
        </div>
    }
}
