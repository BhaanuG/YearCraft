//! Settings page — sectioned profile, appearance swatches, and security controls.

use super::UpdatePrefsBody;
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::SessionInfo;
#[component]
pub fn SettingsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (sessions, set_sessions) = signal(Vec::<SessionInfo>::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<SessionInfo>>("/api/auth/sessions").await {
                    set_sessions.set(list);
                }
            });
        }
    });

    let save_prefs = move |_| {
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
                    auth.show_toast("Preferences saved.");
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let accents = [
        ("Forest Sage", "#2d5a43"),
        ("Terracotta", "#b4533c"),
        ("Slate Ink", "#2f4858"),
        ("Warm Plum", "#6b4c6a"),
        ("Amber Ochre", "#9a6b2f"),
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Workspace"</div>
                <h1>"Settings"</h1>
            </div>
            <button type="button" class="yc-btn yc-btn-primary" on:click=save_prefs>"Save changes"</button>
        </header>

        <div class="yc-settings-layout">
            <nav class="yc-settings-nav" aria-label="Settings sections">
                <a href="#profile">"Profile"</a>
                <a href="#appearance">"Appearance"</a>
                <a href="#security">"Security"</a>
            </nav>

            <div class="yc-stack" style="gap:20px">
                <Card>
                    <div id="profile">
                        <h2>"Profile"</h2>
                        <p class="yc-subtle yc-mt-1">"How YearCraft greets you each morning."</p>
                        <form
                            class="yc-stack yc-mt-2"
                            style="max-width:420px"
                            on:submit=move |ev: leptos::ev::SubmitEvent| {
                                ev.prevent_default();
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
                                            auth.show_toast("Preferences saved.");
                                        }
                                        Err(e) => auth.show_toast(e),
                                    }
                                });
                            }
                        >
                            <label class="yc-eyebrow">"Display name"</label>
                            <input type="text" class="yc-input" placeholder="Your name" prop:value=move || auth.display_name.get() on:input=move |ev| auth.display_name.set(event_target_value(&ev))/>
                            <label class="yc-eyebrow yc-mt-1">"Personal word for 2027"</label>
                            <input type="text" class="yc-input" placeholder="e.g. Steady, Curious, Build" prop:value=move || auth.year_word.get() on:input=move |ev| auth.year_word.set(event_target_value(&ev))/>
                            <div class="yc-row yc-mt-1">
                                <button type="submit" class="yc-btn yc-btn-sm yc-btn-primary">"Save profile"</button>
                            </div>
                        </form>
                    </div>
                </Card>

                <Card>
                    <div id="appearance">
                        <h2>"Appearance & Living Environment"</h2>
                        <p class="yc-subtle yc-mt-1">"Follow the natural day-night cycle automatically, lock light or dark mode, or preview any of the six scenes."</p>
                        <div class="yc-row yc-mt-2">
                            <div class="yc-seg yc-seg-wrap">
                                <button
                                    type="button"
                                    class=move || if auth.theme_mode.get() == "system" && auth.scene_preference.get() == "auto" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| { auth.theme_mode.set("system".into()); auth.scene_preference.set("auto".into()); }
                                >"Automatic"</button>
                                <button
                                    type="button"
                                    class=move || if auth.theme_mode.get() == "light" && auth.scene_preference.get() == "auto" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| { auth.theme_mode.set("light".into()); auth.scene_preference.set("auto".into()); }
                                >"Always Light"</button>
                                <button
                                    type="button"
                                    class=move || if auth.theme_mode.get() == "dark" && auth.scene_preference.get() == "auto" { "yc-seg-btn active" } else { "yc-seg-btn" }
                                    on:click=move |_| { auth.theme_mode.set("dark".into()); auth.scene_preference.set("auto".into()); }
                                >"Always Dark"</button>
                            </div>
                        </div>

                        <div class="yc-eyebrow yc-mt-3">"Live 6-phase scene preview"</div>
                        <div class="yc-phase-grid yc-mt-1">
                            {yearcraft_shared::environment::EnvironmentPhase::ALL.into_iter().map(|phase| {
                                let p_str = phase.as_str();
                                let pal = yearcraft_shared::environment::resolve_environment(phase.anchor_minute(), None, Some(phase)).palette;
                                let bg_style = format!("background:linear-gradient(180deg, {} 0%, {} 100%)", pal.sky_top, pal.sky_bottom);
                                view! {
                                    <button
                                        type="button"
                                        class=move || if auth.scene_preference.get() == p_str { "yc-phase-card active" } else { "yc-phase-card" }
                                        on:click=move |_| auth.scene_preference.set(p_str.to_string())
                                    >
                                        <span class="yc-phase-swatch" style=bg_style></span>
                                        <span class="yc-phase-label">{phase.label()}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>

                        <div class="yc-eyebrow yc-mt-3">"Accent color"</div>
                        <div class="yc-swatch-row yc-mt-1">
                            {accents.into_iter().map(|(label, hex)| view! {
                                <button
                                    type="button"
                                    class=move || if auth.primary_color.get().eq_ignore_ascii_case(hex) { "yc-swatch active" } else { "yc-swatch" }
                                    on:click=move |_| auth.primary_color.set(hex.to_string())
                                >
                                    <span class="yc-swatch-dot" style=format!("background:{hex}")></span>
                                    <span>{label}</span>
                                </button>
                            }).collect_view()}
                        </div>
                        <label class="yc-check-label yc-mt-3">
                            <input type="checkbox" class="yc-checkbox" prop:checked=move || auth.reduced_motion.get() on:change=move |_| auth.reduced_motion.update(|r| *r = !*r)/>
                            <span>"Reduce motion and transitions"</span>
                        </label>
                    </div>
                </Card>

                <Card>
                    <div id="security">
                        <h2>"Security & Active Sessions"</h2>
                        <p class="yc-subtle yc-mt-1">"Signed-in devices using your account."</p>
                        <div class="yc-mt-2">
                            <Show
                                when=move || !sessions.get().is_empty()
                                fallback=|| view! { <p class="yc-subtle">"Sign in to manage active sessions."</p> }
                            >
                                <ul class="yc-list">
                                    <For each=move || sessions.get() key=|s| s.id let:s>
                                        <li class="yc-task-row">
                                            <span class="yc-muted yc-ellipsis">
                                                {if s.is_current { "This browser (current)".to_string() } else { s.user_agent.clone().unwrap_or_else(|| "Signed-in browser".into()) }}
                                            </span>
                                            <Show when=move || !s.is_current>
                                                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                                    let sid = s.id;
                                                    api::spawn(async move {
                                                        if api::send_empty("DELETE", &format!("/api/auth/sessions/{sid}")).await.is_ok() {
                                                            set_sessions.update(|l| l.retain(|x| x.id != sid));
                                                        }
                                                    });
                                                }>"Revoke"</button>
                                            </Show>
                                        </li>
                                    </For>
                                </ul>
                            </Show>
                        </div>
                    </div>
                </Card>

                <Card>
                    <div id="account">
                        <h2>"Data & Account"</h2>
                        <p class="yc-subtle yc-mt-1">"Export a copy of your data or permanently delete your account."</p>
                        <div class="yc-row yc-mt-2">
                            <a href="/api/account/export" class="yc-btn yc-btn-sm" download="yearcraft-export.json">"Export data (JSON)"</a>
                            <button
                                type="button"
                                class="yc-btn yc-btn-sm"
                                style="color:var(--yc-danger);border-color:rgba(180,60,50,0.35)"
                                on:click=move |_| {
                                    api::spawn(async move {
                                        match api::send_empty("DELETE", "/api/account").await {
                                            Ok(_) => {
                                                auth.user_id.set(None);
                                                auth.display_name.set(String::new());
                                                auth.show_toast("Your account has been permanently deleted.");
                                            }
                                            Err(e) => auth.show_toast(e),
                                        }
                                    });
                                }
                            >"Delete account"</button>
                        </div>
                    </div>
                </Card>
            </div>
        </div>
    }
}
