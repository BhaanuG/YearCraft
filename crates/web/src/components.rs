//! Application shell, grouped navigation with crisp inline icons, and authentication modal.

use crate::{api, AuthState};
use leptos::prelude::*;
use leptos_router::components::A;
use serde::Deserialize;
use uuid::Uuid;
use yearcraft_shared::{LoginRequest, RegisterRequest, UserPreferences};

/// Minimal clean paper surface container.
#[component]
pub fn Card(#[prop(optional, into)] class: String, children: Children) -> impl IntoView {
    let cls = if class.is_empty() {
        "yc-card".to_string()
    } else {
        format!("yc-card {class}")
    };
    view! { <section class=cls>{children()}</section> }
}

/// Centralized subtle watercolor landscape backdrop with time-of-day atmospheric tinting
/// and restrained pure-CSS weather overlays (rain, snow, clear-night stars).
/// Rendered once at the application root behind all workspace surfaces.
#[component]
pub fn AtmosphericBackdrop() -> impl IntoView {
    view! {
        <div class="yc-backdrop" aria-hidden="true">
            <img
                src="/assets/landscape-bg.webp"
                alt=""
                class="yc-backdrop-img"
                decoding="async"
                loading="eager"
            />
            <div class="yc-backdrop-veil"></div>
            <div class="yc-weather-layer yc-weather-stars"></div>
            <div class="yc-weather-layer yc-weather-rain"></div>
            <div class="yc-weather-layer yc-weather-snow"></div>
        </div>
    }
}

/// Clean top navigation bar shown ONLY on public (signed-out) pages (/Home, /Sign-In, /Sign-Up).
#[component]
pub fn PublicHeader() -> impl IntoView {
    view! {
        <header class="yc-public-nav">
            <div class="yc-public-nav-inner">
                <a href="/Home.rs" class="yc-brand" style="padding:0">
                    <span class="yc-brand-mark" aria-hidden="true">
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M3 19l6-10 4 6 3-5 5 9"/>
                        </svg>
                    </span>
                    <span class="yc-brand-name">"YearCraft"</span>
                    <span class="yc-brand-year">"2027"</span>
                </a>
                <nav class="yc-row" aria-label="Public navigation">
                    <a href="/Sign-In.rs" class="yc-btn yc-btn-sm">"Sign in"</a>
                    <a href="/Sign-Up.rs" class="yc-btn yc-btn-sm yc-btn-primary">"Create account"</a>
                </nav>
            </div>
        </header>
    }
}

/// Calm, atmospheric brand splash shown briefly while verifying session state.
#[component]
pub fn WorkspaceLoader() -> impl IntoView {
    view! {
        <div class="yc-workspace-loader" role="status" aria-live="polite">
            <div class="yc-loader-card">
                <div class="yc-loader-mark" aria-hidden="true">
                    <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M3 19l6-10 4 6 3-5 5 9"/>
                    </svg>
                </div>
                <div class="yc-loader-title">"YearCraft"</div>
                <div class="yc-loader-subtitle">"Opening your workspace"</div>
                <div class="yc-loader-track" aria-hidden="true">
                    <span class="yc-loader-bar"></span>
                </div>
            </div>
        </div>
    }
}

/// Gate shown when a signed-out visitor attempts to open a private planner route.
/// Waits for `auth.auth_checked` so signed-in users never see a Sign-In flash on refresh.
#[component]
pub fn AuthGate() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    view! {
        <Show
            when=move || auth.auth_checked.get()
            fallback=|| view! { <WorkspaceLoader/> }
        >
            <div class="yc-auth-gate">
                <Card>
                    <div class="yc-eyebrow">"Private Workspace"</div>
                    <h1 class="yc-mt-1">"Sign in to access YearCraft"</h1>
                    <p class="yc-muted yc-mt-2" style="line-height:1.65">
                        "Your tasks, habits, health logs, goals, finances, journal, and vision board are private. Sign in or create an account to open your personal workspace."
                    </p>
                    <div class="yc-row yc-mt-3">
                        <a href="/Sign-In.rs" class="yc-btn yc-btn-primary">"Sign in"</a>
                        <a href="/Sign-Up.rs" class="yc-btn">"Create account"</a>
                        <a href="/Home.rs" class="yc-btn yc-btn-ghost">"← Back to Home"</a>
                    </div>
                </Card>
            </div>
        </Show>
    }
}

fn nav_icon(name: &'static str) -> impl IntoView {
    let path = match name {
        "home" => "M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5.5v-6.5h-5V21H4a1 1 0 0 1-1-1v-9.5z",
        "today" => "M12 3v2m0 14v2M4.93 4.93l1.41 1.41m11.32 11.32l1.41 1.41M3 12h2m14 0h2M4.93 19.07l1.41-1.41m11.32-11.32l1.41-1.41M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
        "focus" => "M10 2h4M12 14l3-3M12 6a8 8 0 1 0 0 16 8 8 0 0 0 0-16z",
        "calendar" => "M8 2v4m8-4v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
        "health" => "M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78L12 21.23l8.84-8.84a5.5 5.5 0 0 0 0-7.78z",
        "goals" => "M3 20l6-11 4 7 3-5 5 9H3z",
        "dots" => "M5 5h3v3H5zm5.5 0h3v3h-3zM16 5h3v3h-3zM5 10.5h3v3H5zm5.5 0h3v3h-3zM16 10.5h3v3h-3zM5 16h3v3H5zm5.5 0h3v3h-3zM16 16h3v3h-3z",
        "reset" => "M4 19.5A2.5 2.5 0 0 1 6.5 17H20M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z",
        "finances" => "M2 7h20v12H2zM2 11h20M6 15h4",
        "content" => "M4 4h6v16H4zM14 4h6v9h-6z",
        "vision" => "M3 3h8v10H3zM13 3h8v6h-8zM13 11h8v10h-8zM3 15h8v6H3z",
        "settings" => "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.2.6.75 1 1.4 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
        _ => "M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
    };
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d=path/>
        </svg>
    }
}

/// Primary grouped navigation rail (sticky on desktop, bottom bar on mobile).
#[component]
pub fn Sidebar() -> impl IntoView {
    let auth = expect_context::<AuthState>();

    let daily = [
        ("/Home.rs", "Home", "home"),
        ("/Today.rs", "Today", "today"),
        ("/Focus.rs", "Focus", "focus"),
        ("/Calendar.rs", "Calendar", "calendar"),
        ("/Health.rs", "Health", "health"),
    ];
    let growth = [
        ("/Insights.rs", "Insights", "dots"),
        ("/Goals.rs", "Goals", "goals"),
        ("/Year-In-Dots.rs", "Year in Dots", "dots"),
        ("/Monthly-Reset.rs", "Reset", "reset"),
    ];
    let studio = [
        ("/Finances.rs", "Finances", "finances"),
        ("/Library.rs", "Library", "content"),
        ("/Content.rs", "Content", "content"),
        ("/Vision-Board.rs", "Vision", "vision"),
    ];

    let on_logout = move |_| {
        api::spawn(async move {
            let _ = api::send_empty("POST", "/api/auth/logout").await;
            auth.user_id.set(None);
            auth.display_name.set(String::new());
            auth.show_toast("Signed out.");
        });
    };

    let make_href = move |base: &'static str| {
        let page = base.trim_end_matches(".rs");
        if auth.user_id.get().is_some() {
            let now = chrono::Local::now();
            format!(
                "{page}/{}/{}/{}/{}.rs",
                auth.username_slug(),
                now.format("%Y"),
                now.format("%B"),
                now.format("%d")
            )
        } else {
            base.to_string()
        }
    };

    let mobile_open = RwSignal::new(false);

    view! {
        <header class="yc-mobile-topbar" aria-label="Mobile navigation">
            <a href="/Home.rs" class="yc-brand" style="padding:0">
                <span class="yc-brand-mark" aria-hidden="true">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M3 19l6-10 4 6 3-5 5 9"/>
                    </svg>
                </span>
                <span class="yc-brand-name">"YearCraft"</span>
            </a>
            <button
                type="button"
                class="yc-hamburger-btn"
                aria-label="Toggle menu"
                aria-expanded=move || if mobile_open.get() { "true" } else { "false" }
                on:click=move |_| mobile_open.update(|v| *v = !*v)
            >
                <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                    <Show
                        when=move || mobile_open.get()
                        fallback=|| view! {
                            <path d="M4 7h16M4 12h16M4 17h16"/>
                        }
                    >
                        <path d="M6 6l12 12M18 6L6 18"/>
                    </Show>
                </svg>
            </button>
        </header>

        <Show when=move || mobile_open.get()>
            <div class="yc-mobile-backdrop" on:click=move |_| mobile_open.set(false)></div>
        </Show>

        <aside
            class=move || if mobile_open.get() { "yc-sidebar yc-mobile-open" } else { "yc-sidebar" }
            aria-label="Primary navigation"
            on:click=move |_| {
                if mobile_open.get_untracked() {
                    mobile_open.set(false);
                }
            }
        >
            <a href="/Home.rs" class="yc-brand">
                <span class="yc-brand-mark" aria-hidden="true">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M3 19l6-10 4 6 3-5 5 9"/>
                    </svg>
                </span>
                <span class="yc-brand-name">"YearCraft"</span>
                <span class="yc-brand-year">"2027"</span>
            </a>

            <div class="yc-nav-group">
                <div class="yc-nav-group-label">"Daily"</div>
                {daily.into_iter().map(|(href, label, icon)| view! {
                    <A href=move || make_href(href) attr:class="yc-nav-link">
                        {nav_icon(icon)}
                        <span>{label}</span>
                    </A>
                }).collect_view()}
            </div>

            <div class="yc-nav-group">
                <div class="yc-nav-group-label">"Growth"</div>
                {growth.into_iter().map(|(href, label, icon)| view! {
                    <A href=move || make_href(href) attr:class="yc-nav-link">
                        {nav_icon(icon)}
                        <span>{label}</span>
                    </A>
                }).collect_view()}
            </div>

            <div class="yc-nav-group">
                <div class="yc-nav-group-label">"Life & Studio"</div>
                {studio.into_iter().map(|(href, label, icon)| view! {
                    <A href=move || make_href(href) attr:class="yc-nav-link">
                        {nav_icon(icon)}
                        <span>{label}</span>
                    </A>
                }).collect_view()}
            </div>

            <div class="yc-sidebar-bottom">
                <A href=move || make_href("/Settings.rs") attr:class="yc-nav-link">
                    {nav_icon("settings")}
                    <span>"Settings"</span>
                </A>

                <Show
                    when=move || auth.user_id.get().is_some()
                    fallback=move || view! {
                        <div class="yc-stack" style="gap:6px">
                            <A href="/Sign-In.rs" attr:class="yc-btn yc-btn-primary yc-btn-full">
                                "Sign in"
                            </A>
                            <A href="/Sign-Up.rs" attr:class="yc-btn yc-btn-full yc-btn-sm">
                                "Create account"
                            </A>
                        </div>
                    }
                >
                    <div class="yc-account-row">
                        <div class="yc-account-info">
                            <span class="yc-avatar">
                                {move || {
                                    auth.display_name.get().chars().next()
                                        .map(|c| c.to_ascii_uppercase().to_string())
                                        .unwrap_or_else(|| "Y".to_string())
                                }}
                            </span>
                            <span class="yc-ellipsis">
                                {move || {
                                    let n = auth.display_name.get();
                                    if n.trim().is_empty() { "Account".to_string() } else { n }
                                }}
                            </span>
                        </div>
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=on_logout>
                            "Out"
                        </button>
                    </div>
                </Show>
            </div>
        </aside>
    }
}

#[derive(Deserialize)]
struct MePayload {
    user_id: Uuid,
    preferences: UserPreferences,
}

#[derive(Deserialize)]
struct AuthOk {
    #[allow(dead_code)]
    user_id: Option<Uuid>,
}

/// Editorial authentication modal for signing in or creating a YearCraft account.
#[component]
pub fn AuthModal() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = StoredValue::new_local(leptos_router::hooks::use_navigate());
    let (is_register, set_is_register) = signal(false);
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (display_name, set_display_name) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (submitting, set_submitting) = signal(false);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);
        let em = email.get().trim().to_string();
        let pw = password.get();
        let dn = display_name.get().trim().to_string();
        if em.is_empty() || pw.is_empty() {
            set_error_msg.set(Some("Please enter your email and password.".into()));
            return;
        }
        if is_register.get() && pw.len() < 10 {
            set_error_msg.set(Some("Password must be at least 10 characters.".into()));
            return;
        }
        set_submitting.set(true);
        let reg = is_register.get();
        api::spawn(async move {
            let res: Result<AuthOk, String> = if reg {
                let body = RegisterRequest {
                    email: em,
                    password: pw,
                    display_name: if dn.is_empty() { None } else { Some(dn) },
                };
                api::send_json("POST", "/api/auth/register", &body).await
            } else {
                let body = LoginRequest {
                    email: em,
                    password: pw,
                };
                api::send_json("POST", "/api/auth/login", &body).await
            };
            match res {
                Ok(_) => {
                    if let Ok(me) = api::get_json::<MePayload>("/api/auth/me").await {
                        auth.user_id.set(Some(me.user_id));
                        auth.apply_prefs(me.preferences);
                    }
                    set_password.set(String::new());
                    auth.auth_modal_open.set(false);
                    navigate.with_value(|nav| nav("/Home.rs", Default::default()));
                    auth.show_toast(if reg {
                        "Welcome to YearCraft. Your workspace is ready."
                    } else {
                        "Welcome back."
                    });
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_submitting.set(false);
        });
    };

    view! {
        <Show when=move || auth.auth_modal_open.get()>
            <div class="yc-modal-backdrop" role="dialog" aria-modal="true" aria-label="Account sign in">
                <div class="yc-modal-card">
                    <div class="yc-row-between">
                        <h2 class="yc-serif">{move || if is_register.get() { "Create your space" } else { "Sign in to YearCraft" }}</h2>
                        <button type="button" class="yc-icon-btn" aria-label="Close" on:click=move |_| auth.auth_modal_open.set(false)>"×"</button>
                    </div>
                    <p class="yc-muted yc-mt-1">
                        {move || if is_register.get() {
                            "Keep your plans, habits, journal, and finances private and synced everywhere."
                        } else {
                            "Pick up right where you left off."
                        }}
                    </p>
                    <div class="yc-seg yc-mt-2">
                        <button type="button" class=move || if !is_register.get() { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| { set_is_register.set(false); set_error_msg.set(None); }>"Sign in"</button>
                        <button type="button" class=move || if is_register.get() { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| { set_is_register.set(true); set_error_msg.set(None); }>"Create account"</button>
                    </div>
                    <form class="yc-stack yc-mt-2" on:submit=on_submit>
                        <Show when=move || is_register.get()>
                            <input type="text" class="yc-input" placeholder="Your name" prop:value=display_name on:input=move |ev| set_display_name.set(event_target_value(&ev))/>
                        </Show>
                        <input type="email" class="yc-input" placeholder="Email address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                        <input type="password" class="yc-input" placeholder="Password (10+ characters)" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                        <Show when=move || error_msg.get().is_some()>
                            <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                        </Show>
                        <button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                            {move || if submitting.get() { "Please wait..." } else if is_register.get() { "Create account" } else { "Continue" }}
                        </button>
                    </form>
                </div>
            </div>
        </Show>
    }
}

/// Handcrafted minimalist botanical SVG avatar for each reminder companion character.
pub fn companion_avatar_svg(kind: &str) -> impl IntoView {
    match kind {
        "rabbit" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <ellipse cx="23" cy="18" rx="6" ry="15" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.5"/>
                <ellipse cx="23" cy="19" rx="3" ry="10" fill="#e0b5b5"/>
                <ellipse cx="41" cy="18" rx="6" ry="15" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.5"/>
                <ellipse cx="41" cy="19" rx="3" ry="10" fill="#e0b5b5"/>
                <circle cx="32" cy="39" r="18" fill="#efeae1" stroke="#9e9689" stroke-width="1.5"/>
                <circle cx="25" cy="37" r="2.5" fill="#2c2a26"/>
                <circle cx="39" cy="37" r="2.5" fill="#2c2a26"/>
                <ellipse cx="32" cy="42" rx="3" ry="2.2" fill="#d99a9a"/>
                <path d="M27 46 Q32 49 37 46" fill="none" stroke="#5b544c" stroke-width="2" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "lion" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <circle cx="32" cy="36" r="22" fill="#a86a32"/>
                <circle cx="17" cy="24" r="6" fill="#d49e56"/>
                <circle cx="47" cy="24" r="6" fill="#d49e56"/>
                <circle cx="32" cy="37" r="15" fill="#e6b874"/>
                <circle cx="26" cy="35" r="2.4" fill="#2c2015"/>
                <circle cx="38" cy="35" r="2.4" fill="#2c2015"/>
                <path d="M29 40 L35 40 L32 43 Z" fill="#6b3e1d"/>
                <path d="M27 45 Q32 49 37 45" fill="none" stroke="#6b3e1d" stroke-width="2" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "tiger" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <circle cx="17" cy="22" r="6.5" fill="#d97b32"/>
                <circle cx="47" cy="22" r="6.5" fill="#d97b32"/>
                <circle cx="32" cy="37" r="18" fill="#e2873d"/>
                <path d="M26 21 L29 28 M32 19 L32 27 M38 21 L35 28" stroke="#362214" stroke-width="2.6" stroke-linecap="round"/>
                <path d="M16 36 L22 36 M42 36 L48 36 M17 41 L23 40 M41 40 L47 41" stroke="#362214" stroke-width="2.2" stroke-linecap="round"/>
                <ellipse cx="32" cy="44" rx="8" ry="6" fill="#f7ebd8"/>
                <circle cx="25" cy="35" r="2.5" fill="#23180f"/>
                <circle cx="39" cy="35" r="2.5" fill="#23180f"/>
                <path d="M29 41 L35 41 L32 44 Z" fill="#472a18"/>
                <path d="M28 47 Q32 49.5 36 47" fill="none" stroke="#472a18" stroke-width="1.8" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "elephant" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <ellipse cx="14" cy="35" rx="10" ry="13" fill="#8fa0ad"/>
                <ellipse cx="14" cy="35" rx="6" ry="9" fill="#c7b5bc"/>
                <ellipse cx="50" cy="35" rx="10" ry="13" fill="#8fa0ad"/>
                <ellipse cx="50" cy="35" rx="6" ry="9" fill="#c7b5bc"/>
                <circle cx="32" cy="35" r="17" fill="#9fb0bd"/>
                <circle cx="25" cy="32" r="2.4" fill="#212930"/>
                <circle cx="39" cy="32" r="2.4" fill="#212930"/>
                <path d="M28 38 Q32 36 36 38 L35 52 Q32 56 29 52 Z" fill="#8b9eab"/>
                <path d="M28 45 H36 M28.5 49 H35.5" stroke="#70828f" stroke-width="1.2" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "panda" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <circle cx="17" cy="21" r="7" fill="#282b2e"/>
                <circle cx="47" cy="21" r="7" fill="#282b2e"/>
                <circle cx="32" cy="37" r="18" fill="#f5f4f0" stroke="#d0cdc6" stroke-width="1.5"/>
                <ellipse cx="24" cy="35" rx="5.2" ry="6.2" transform="rotate(-12 24 35)" fill="#282b2e"/>
                <ellipse cx="40" cy="35" rx="5.2" ry="6.2" transform="rotate(12 40 35)" fill="#282b2e"/>
                <circle cx="24.5" cy="34.5" r="2" fill="#f5f4f0"/>
                <circle cx="39.5" cy="34.5" r="2" fill="#f5f4f0"/>
                <ellipse cx="32" cy="42" rx="3.4" ry="2.2" fill="#282b2e"/>
                <path d="M27 46 Q32 49.5 37 46" fill="none" stroke="#282b2e" stroke-width="2" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "fox" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <path d="M14 29 L19 10 L30 23 Z" fill="#c95b2b"/>
                <path d="M18 26 L21 15 L27 23 Z" fill="#f4dcc4"/>
                <path d="M50 29 L45 10 L34 23 Z" fill="#c95b2b"/>
                <path d="M46 26 L43 15 L37 23 Z" fill="#f4dcc4"/>
                <path d="M12 36 Q14 22 32 22 Q50 22 52 36 Q48 51 32 54 Q16 51 12 36 Z" fill="#d96b34"/>
                <path d="M13 38 Q22 39 32 53 Q20 51 13 38 Z" fill="#f6efe6"/>
                <path d="M51 38 Q42 39 32 53 Q44 51 51 38 Z" fill="#f6efe6"/>
                <circle cx="24" cy="35" r="2.5" fill="#231a15"/>
                <circle cx="40" cy="35" r="2.5" fill="#231a15"/>
                <ellipse cx="32" cy="46" rx="3.8" ry="2.6" fill="#2b211c"/>
            </svg>
        }.into_any(),
        "owl" => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <path d="M15 24 L19 11 L27 20 Z" fill="#46536b"/>
                <path d="M49 24 L45 11 L37 20 Z" fill="#46536b"/>
                <ellipse cx="32" cy="38" rx="19" ry="18" fill="#52607a"/>
                <ellipse cx="32" cy="43" rx="12" ry="11" fill="#d7dce3"/>
                <circle cx="24" cy="32" r="7.5" fill="#f2f4f7"/>
                <circle cx="40" cy="32" r="7.5" fill="#f2f4f7"/>
                <circle cx="24" cy="32" r="3.4" fill="#d89b32"/>
                <circle cx="40" cy="32" r="3.4" fill="#d89b32"/>
                <circle cx="24" cy="32" r="1.8" fill="#1d222b"/>
                <circle cx="40" cy="32" r="1.8" fill="#1d222b"/>
                <path d="M29 37 L35 37 L32 43 Z" fill="#d99438"/>
            </svg>
        }.into_any(),
        _ => view! {
            <svg viewBox="0 0 64 64" width="52" height="52" aria-hidden="true">
                <circle cx="32" cy="36" r="19" fill="#2d5a43"/>
                <path d="M32 17 C24 8, 12 12, 16 22 C22 21, 28 20, 32 17 Z" fill="#6da588"/>
                <path d="M32 17 C40 8, 52 12, 48 22 C42 21, 36 20, 32 17 Z" fill="#528c6e"/>
                <circle cx="25" cy="35" r="2.6" fill="#f7f6f2"/>
                <circle cx="39" cy="35" r="2.6" fill="#f7f6f2"/>
                <path d="M27 42 Q32 46 37 42" fill="none" stroke="#f7f6f2" stroke-width="2.4" stroke-linecap="round"/>
            </svg>
        }.into_any(),
    }
}

/// Calm, original animated botanical Wellness Companion that pops up on a schedule
/// inside YearCraft to gently check in on water, stretching, eyes, and mood.
#[component]
pub fn WellnessCompanion() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (visible, set_visible) = signal(false);
    #[allow(unused_variables)]
    let (prompt_idx, set_prompt_idx) = signal(0usize);
    #[allow(unused_variables)]
    let (character, set_character) = signal("sprout".to_string());
    #[allow(unused_variables)]
    let (entrance, set_entrance) = signal("walk_left".to_string());
    #[allow(unused_variables)]
    let (custom_img, set_custom_img) = signal(Option::<String>::None);
    #[allow(unused_variables)]
    let (custom_path, set_custom_path) = signal(Option::<String>::None);

    let prompts = [
        (
            "Hydration",
            "Did you drink a glass of water?",
            true,
            "drinking_water",
            "hydration",
        ),
        (
            "Stretch",
            "Take 30 seconds to stand up and stretch.",
            false,
            "stretching",
            "stretch",
        ),
        (
            "Mood Check",
            "How are you feeling right now?",
            false,
            "mood_check",
            "mood_check",
        ),
        (
            "Eye Rest",
            "Look 20 feet away for 20 seconds.",
            false,
            "eye_rest",
            "eye_rest",
        ),
        (
            "Breathing",
            "Inhale 4s, exhale 6s — three calm breaths.",
            false,
            "breathing",
            "breathing",
        ),
    ];

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        set_interval(
            move || {
                if auth.user_id.get_untracked().is_none() {
                    return;
                }
                let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
                let enabled = storage
                    .as_ref()
                    .and_then(|s| s.get_item("yc_wellness_enabled").ok().flatten())
                    .map(|v| v != "false")
                    .unwrap_or(true);
                if !enabled {
                    return;
                }
                let interval_mins = storage
                    .as_ref()
                    .and_then(|s| s.get_item("yc_wellness_interval").ok().flatten())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(30)
                    .clamp(1, 240);
                let last_ms = storage
                    .as_ref()
                    .and_then(|s| s.get_item("yc_wellness_last_ms").ok().flatten())
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let now = js_sys::Date::now();
                if last_ms == 0.0 || (now - last_ms) >= (interval_mins as f64 * 60_000.0) {
                    if let Some(s) = storage {
                        if let Some(ch) = s.get_item("yc_wellness_character").ok().flatten() {
                            set_character.set(ch);
                        }
                        if let Some(en) = s.get_item("yc_wellness_entrance").ok().flatten() {
                            set_entrance.set(en);
                        }
                        set_custom_img.set(s.get_item("yc_wellness_custom_img").ok().flatten().filter(|v| !v.is_empty()));
                        set_custom_path.set(s.get_item("yc_wellness_custom_path").ok().flatten().filter(|v| !v.is_empty()));
                        let _ = s.set_item("yc_wellness_last_ms", &format!("{now:.0}"));
                    }
                    set_prompt_idx.update(|i| *i = (*i + 1) % 5);
                    set_visible.set(true);
                }
            },
            std::time::Duration::from_secs(30),
        );
    });

    // Auto-dismiss every Sprout wellness notification after 7 seconds.
    #[cfg(feature = "hydrate")]
    {
        let dismiss_seq = RwSignal::new(0u64);
        Effect::new(move |_| {
            if visible.get() {
                let next = dismiss_seq.get_untracked().wrapping_add(1);
                dismiss_seq.set(next);
                set_timeout(
                    move || {
                        if dismiss_seq.get_untracked() == next && visible.get_untracked() {
                            set_visible.set(false);
                        }
                    },
                    std::time::Duration::from_secs(7),
                );
            }
        });
    }

    // Also allow instant manual preview from the Health page via a lightweight pollable flag.
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        set_interval(
            move || {
                if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                    if s.get_item("yc_wellness_preview").ok().flatten().as_deref() == Some("1") {
                        let _ = s.remove_item("yc_wellness_preview");
                        if let Some(ch) = s.get_item("yc_wellness_character").ok().flatten() {
                            set_character.set(ch);
                        }
                        if let Some(en) = s.get_item("yc_wellness_entrance").ok().flatten() {
                            set_entrance.set(en);
                        }
                        set_custom_img.set(s.get_item("yc_wellness_custom_img").ok().flatten().filter(|v| !v.is_empty()));
                        set_custom_path.set(s.get_item("yc_wellness_custom_path").ok().flatten().filter(|v| !v.is_empty()));
                        set_prompt_idx.update(|i| *i = (*i + 1) % 5);
                        set_visible.set(true);
                    }
                }
            },
            std::time::Duration::from_secs(1),
        );
    });

    let add_water = move |_| {
        let today = chrono::Local::now().date_naive();
        api::spawn(async move {
            let cur = api::get_json::<Option<yearcraft_shared::HealthLog>>(&format!(
                "/api/health-logs?date={today}"
            ))
            .await
            .ok()
            .flatten()
            .map(|h| h.water_glasses)
            .unwrap_or(0);
            let max_g = auth
                .targets
                .get_untracked()
                .water_target_glasses
                .clamp(1, 30);
            let next = (cur + 1).min(max_g);
            #[derive(serde::Serialize)]
            struct WaterBody {
                logged_on: chrono::NaiveDate,
                water_glasses: i16,
            }
            if api::send_json::<_, yearcraft_shared::HealthLog>(
                "PUT",
                "/api/health-logs/water",
                &WaterBody {
                    logged_on: today,
                    water_glasses: next,
                },
            )
            .await
            .is_ok()
            {
                auth.show_toast(format!("Logged water: {next}/{max_g} glasses."));
            }
        });
        set_visible.set(false);
    };

    let log_event = move |action: &'static str| {
        let kind = prompts[prompt_idx.get_untracked()].4;
        api::spawn(async move {
            #[derive(serde::Serialize)]
            struct EvBody {
                kind: &'static str,
                action: &'static str,
            }
            let _ = api::send_json::<_, serde_json::Value>(
                "POST",
                "/api/wellness/events",
                &EvBody { kind, action },
            )
            .await;
        });
    };

    view! {
        <Show when=move || visible.get() && auth.user_id.get().is_some()>
            <aside
                class="yc-companion"
                data-char=move || character.get()
                data-entrance=move || entrance.get()
                data-state=move || prompts[prompt_idx.get()].3
                style=move || {
                    if let Some(raw) = custom_path.get() {
                        let mut parts = raw.split('|');
                        let p1 = parts.next().unwrap_or("-70vw,0vh");
                        let p2 = parts.next().unwrap_or("-28vw,-12vh");
                        let mut c1 = p1.split(',');
                        let mut c2 = p2.split(',');
                        let x1 = c1.next().unwrap_or("-70vw");
                        let y1 = c1.next().unwrap_or("0vh");
                        let x2 = c2.next().unwrap_or("-28vw");
                        let y2 = c2.next().unwrap_or("-12vh");
                        format!("--yc-path-x1:{x1};--yc-path-y1:{y1};--yc-path-x2:{x2};--yc-path-y2:{y2};")
                    } else {
                        String::new()
                    }
                }
                role="status"
                aria-live="polite"
            >
                <div class="yc-companion-avatar" aria-hidden="true">
                    {move || {
                        if character.get() == "custom" {
                            if let Some(url) = custom_img.get() {
                                return view! {
                                    <img src=url alt="Custom companion" class="yc-companion-custom-img"/>
                                }.into_any();
                            }
                        }
                        companion_avatar_svg(&character.get()).into_any()
                    }}
                </div>
                <div class="yc-companion-body">
                    <div class="yc-eyebrow">{move || prompts[prompt_idx.get()].0}</div>
                    <p class="yc-companion-text">{move || prompts[prompt_idx.get()].1}</p>
                    <div class="yc-row yc-mt-1">
                        <Show
                            when=move || prompts[prompt_idx.get()].2
                            fallback=move || view! {
                                <a href="/Today" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| set_visible.set(false)>"Check in"</a>
                            }
                        >
                            <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=add_water>"+1 Glass"</button>
                        </Show>
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| {
                            log_event("snoozed");
                            set_visible.set(false);
                        }>"Later"</button>
                    </div>
                </div>
                <button type="button" class="yc-icon-btn" aria-label="Dismiss reminder" on:click=move |_| {
                    log_event("dismissed");
                    set_visible.set(false);
                }>"×"</button>
            </aside>
        </Show>
    }
}
