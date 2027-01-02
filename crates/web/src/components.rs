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

    let visible = move |label: &str| {
        let name = if label == "Health" { "Wellness" } else { label };
        auth.user_id.get().is_none()
            || auth
                .hidden_modules
                .with(|hidden| !hidden.iter().any(|s| s == name))
    };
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
                {move || daily.into_iter().filter(|(_,name,_)|visible(name)).map(|(href, label, icon)| view! {
                    <A href=move || make_href(href) attr:class="yc-nav-link">
                        {nav_icon(icon)}
                        <span>{label}</span>
                    </A>
                }).collect_view()}
            </div>

            <div class="yc-nav-group">
                <div class="yc-nav-group-label">"Growth"</div>
                {move || growth.into_iter().filter(|(_,name,_)|visible(name)).map(|(href, label, icon)| view! {
                    <A href=move || make_href(href) attr:class="yc-nav-link">
                        {nav_icon(icon)}
                        <span>{label}</span>
                    </A>
                }).collect_view()}
            </div>

            <div class="yc-nav-group">
                <div class="yc-nav-group-label">"Life & Studio"</div>
                {move || studio.into_iter().filter(|(_,name,_)|visible(name)).map(|(href, label, icon)| view! {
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
    let close_button = NodeRef::<leptos::html::Button>::new();
    let submit_button = NodeRef::<leptos::html::Button>::new();
    let password_field = NodeRef::<leptos::html::Input>::new();
    let email_field = NodeRef::<leptos::html::Input>::new();
    let navigate = StoredValue::new_local(leptos_router::hooks::use_navigate());
    let (is_register, set_is_register) = signal(false);
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (display_name, set_display_name) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (submitting, set_submitting) = signal(false);

    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let mut opener: Option<web_sys::HtmlElement> = None;
        Effect::new(move |_| {
            if !auth.auth_modal_open.get() {
                if let Some(el) = opener.take() {
                    let _ = el.focus();
                }
                set_password.set(String::new());
                set_error_msg.set(None);
            } else if let Some(field) = email_field.get() {
                if opener.is_none() {
                    opener = document().active_element().and_then(|e| e.dyn_into().ok());
                    let _ = field.focus();
                }
            }
        });
    }
    let dialog_keys = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            auth.auth_modal_open.set(false);
        }
        #[cfg(feature = "hydrate")]
        if ev.key() == "Tab" {
            let Some(active) = document().active_element() else {
                return;
            };
            let Some(first) = close_button.get() else {
                return;
            };
            let Some(last) = submit_button.get() else {
                return;
            };
            let Some(password) = password_field.get() else {
                return;
            };
            let busy = submitting.get_untracked();
            if ev.shift_key() && active.is_same_node(Some(&first)) {
                ev.prevent_default();
                let _ = if busy { password.focus() } else { last.focus() };
            } else if !ev.shift_key()
                && (active.is_same_node(Some(&last))
                    || (busy && active.is_same_node(Some(&password))))
            {
                ev.prevent_default();
                let _ = first.focus();
            }
        }
    };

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
            <div class="yc-modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="account-dialog-title" on:keydown=dialog_keys>
                <div class="yc-modal-card">
                    <div class="yc-row-between">
                        <h2 id="account-dialog-title" class="yc-serif">{move || if is_register.get() { "Create your space" } else { "Sign in to YearCraft" }}</h2>
                        <button node_ref=close_button type="button" class="yc-icon-btn" aria-label="Close" on:click=move |_| auth.auth_modal_open.set(false)>"×"</button>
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
                            <input aria-label="Your name" autocomplete="name" type="text" class="yc-input" placeholder="Your name" prop:value=display_name on:input=move |ev| set_display_name.set(event_target_value(&ev))/>
                        </Show>
                        <input node_ref=email_field aria-label="Email address" autocomplete="username" type="email" class="yc-input" placeholder="Email address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                        <input node_ref=password_field aria-label="Password" autocomplete=move ||if is_register.get(){"new-password"}else{"current-password"} type="password" class="yc-input" placeholder="Password (10+ characters)" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                        <Show when=move || error_msg.get().is_some()>
                            <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                        </Show>
                        <button node_ref=submit_button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                            {move || if submitting.get() { "Please wait..." } else if is_register.get() { "Create account" } else { "Continue" }}
                        </button>
                    </form>
                </div>
            </div>
        </Show>
    }
}

/// Handcrafted minimalist full-body botanical SVG character for each reminder companion.
pub fn companion_avatar_svg(kind: &str) -> impl IntoView {
    match kind {
        "rabbit" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <circle cx="54" cy="59" r="6" fill="#f7f4ee" stroke="#b5ada0" stroke-width="1.2"/>
                <ellipse cx="40" cy="55" rx="15" ry="16" fill="#efeae1" stroke="#9e9689" stroke-width="1.4"/>
                <ellipse cx="40" cy="58" rx="9" ry="10" fill="#faf7f2"/>
                <ellipse cx="32" cy="70" rx="6.5" ry="4" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.2"/>
                <ellipse cx="48" cy="70" rx="6.5" ry="4" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.2"/>
                <ellipse cx="29" cy="53" rx="4" ry="8" transform="rotate(14 29 53)" fill="#efeae1" stroke="#9e9689" stroke-width="1.2"/>
                <ellipse cx="51" cy="53" rx="4" ry="8" transform="rotate(-14 51 53)" fill="#efeae1" stroke="#9e9689" stroke-width="1.2"/>
                <ellipse cx="33" cy="14" rx="4.8" ry="12" transform="rotate(-8 33 14)" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.3"/>
                <ellipse cx="33" cy="15" rx="2.3" ry="8" transform="rotate(-8 33 15)" fill="#e0b5b5"/>
                <ellipse cx="47" cy="14" rx="4.8" ry="12" transform="rotate(8 47 14)" fill="#e8e2d8" stroke="#9e9689" stroke-width="1.3"/>
                <ellipse cx="47" cy="15" rx="2.3" ry="8" transform="rotate(8 47 15)" fill="#e0b5b5"/>
                <circle cx="40" cy="31" r="13.5" fill="#efeae1" stroke="#9e9689" stroke-width="1.4"/>
                <circle cx="35" cy="29.5" r="2.1" fill="#2c2a26"/>
                <circle cx="45" cy="29.5" r="2.1" fill="#2c2a26"/>
                <ellipse cx="40" cy="33.5" rx="2.6" ry="1.9" fill="#d99a9a"/>
                <path d="M36 37 Q40 39.5 44 37" fill="none" stroke="#5b544c" stroke-width="1.6" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "lion" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M55 59 Q68 58 66 44" fill="none" stroke="#d49e56" stroke-width="4" stroke-linecap="round"/>
                <circle cx="66" cy="42" r="4.5" fill="#8f5322"/>
                <ellipse cx="40" cy="56" rx="16" ry="14" fill="#dfab62"/>
                <ellipse cx="40" cy="58" rx="9" ry="9" fill="#f2cfa0"/>
                <rect x="27" y="61" width="8" height="12" rx="4" fill="#d49e56"/>
                <rect x="45" y="61" width="8" height="12" rx="4" fill="#d49e56"/>
                <circle cx="40" cy="29" r="19" fill="#9c5f2b"/>
                <circle cx="28" cy="18" r="5" fill="#d49e56"/>
                <circle cx="52" cy="18" r="5" fill="#d49e56"/>
                <circle cx="40" cy="30" r="12.5" fill="#e6b874"/>
                <circle cx="35.5" cy="28" r="2.1" fill="#2c2015"/>
                <circle cx="44.5" cy="28" r="2.1" fill="#2c2015"/>
                <path d="M37.5 32.5 L42.5 32.5 L40 35.5 Z" fill="#6b3e1d"/>
                <path d="M36 37 Q40 40 44 37" fill="none" stroke="#6b3e1d" stroke-width="1.6" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "tiger" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M55 60 Q69 57 67 43" fill="none" stroke="#e2873d" stroke-width="4.5" stroke-linecap="round"/>
                <path d="M64 53 L67 51 M66 47 L69 46" stroke="#362214" stroke-width="2" stroke-linecap="round"/>
                <ellipse cx="40" cy="56" rx="16.5" ry="14.5" fill="#e2873d"/>
                <ellipse cx="40" cy="59" rx="9" ry="9" fill="#f7ebd8"/>
                <path d="M25 53 L30 55 M26 59 L31 60 M50 55 L55 53 M49 60 L54 59" stroke="#362214" stroke-width="2" stroke-linecap="round"/>
                <rect x="27" y="62" width="8.5" height="11.5" rx="4.2" fill="#d97b32"/>
                <rect x="44.5" y="62" width="8.5" height="11.5" rx="4.2" fill="#d97b32"/>
                <circle cx="28" cy="18" r="5.2" fill="#d97b32"/>
                <circle cx="52" cy="18" r="5.2" fill="#d97b32"/>
                <circle cx="40" cy="30" r="14" fill="#e2873d"/>
                <path d="M35 18 L37 23 M40 16.5 L40 22 M45 18 L43 23" stroke="#362214" stroke-width="2" stroke-linecap="round"/>
                <path d="M27 29 L32 29.5 M48 29.5 L53 29" stroke="#362214" stroke-width="1.8" stroke-linecap="round"/>
                <ellipse cx="40" cy="35" rx="6.5" ry="4.8" fill="#f7ebd8"/>
                <circle cx="35" cy="28.5" r="2.1" fill="#23180f"/>
                <circle cx="45" cy="28.5" r="2.1" fill="#23180f"/>
                <path d="M38 33 L42 33 L40 35.5 Z" fill="#472a18"/>
                <path d="M36.5 37.5 Q40 39.5 43.5 37.5" fill="none" stroke="#472a18" stroke-width="1.5" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "elephant" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M56 57 Q64 59 64 65" fill="none" stroke="#7d8f9d" stroke-width="2.5" stroke-linecap="round"/>
                <ellipse cx="40" cy="54" rx="18" ry="15" fill="#9fb0bd"/>
                <rect x="26" y="61" width="9" height="12.5" rx="4" fill="#8b9eab"/>
                <rect x="45" y="61" width="9" height="12.5" rx="4" fill="#8b9eab"/>
                <ellipse cx="22" cy="30" rx="9" ry="11" fill="#8fa0ad"/>
                <ellipse cx="22" cy="30" rx="5.5" ry="7.5" fill="#c7b5bc"/>
                <ellipse cx="58" cy="30" rx="9" ry="11" fill="#8fa0ad"/>
                <ellipse cx="58" cy="30" rx="5.5" ry="7.5" fill="#c7b5bc"/>
                <circle cx="40" cy="30" r="14" fill="#9fb0bd"/>
                <circle cx="34.5" cy="27.5" r="2.1" fill="#212930"/>
                <circle cx="45.5" cy="27.5" r="2.1" fill="#212930"/>
                <path d="M36 33 Q40 31 44 33 L43.5 47 Q42 52 38 49 L36.5 45 Z" fill="#8b9eab"/>
                <path d="M37 39 H43 M37.5 43 H42.5" stroke="#70828f" stroke-width="1.2" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "panda" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <ellipse cx="40" cy="55" rx="18" ry="16" fill="#f5f4f0" stroke="#cfcbc3" stroke-width="1.4"/>
                <ellipse cx="25" cy="49" rx="6" ry="10" transform="rotate(22 25 49)" fill="#282b2e"/>
                <ellipse cx="55" cy="49" rx="6" ry="10" transform="rotate(-22 55 49)" fill="#282b2e"/>
                <ellipse cx="30" cy="68" rx="7.5" ry="5.5" fill="#282b2e"/>
                <ellipse cx="50" cy="68" rx="7.5" ry="5.5" fill="#282b2e"/>
                <circle cx="28" cy="18" r="5.8" fill="#282b2e"/>
                <circle cx="52" cy="18" r="5.8" fill="#282b2e"/>
                <circle cx="40" cy="30" r="14.5" fill="#f5f4f0" stroke="#cfcbc3" stroke-width="1.4"/>
                <ellipse cx="34" cy="28.5" rx="4.2" ry="5" transform="rotate(-12 34 28.5)" fill="#282b2e"/>
                <ellipse cx="46" cy="28.5" rx="4.2" ry="5" transform="rotate(12 46 28.5)" fill="#282b2e"/>
                <circle cx="34.4" cy="28" r="1.6" fill="#f5f4f0"/>
                <circle cx="45.6" cy="28" r="1.6" fill="#f5f4f0"/>
                <ellipse cx="40" cy="34" rx="2.8" ry="1.9" fill="#282b2e"/>
                <path d="M36 37.5 Q40 40 44 37.5" fill="none" stroke="#282b2e" stroke-width="1.6" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        "fox" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M52 60 Q68 58 68 42 Q60 44 54 52 Z" fill="#d96b34"/>
                <path d="M68 42 Q65 48 61 50 Q65 50 68 46 Z" fill="#f6efe6"/>
                <ellipse cx="40" cy="56" rx="14" ry="14" fill="#d96b34"/>
                <ellipse cx="40" cy="56" rx="8.5" ry="10.5" fill="#f6efe6"/>
                <rect x="29" y="61" width="7" height="12" rx="3.5" fill="#3a2a23"/>
                <rect x="44" y="61" width="7" height="12" rx="3.5" fill="#3a2a23"/>
                <path d="M26 24 L30 9 L37 21 Z" fill="#c95b2b"/>
                <path d="M29 22 L31 13 L35 21 Z" fill="#f4dcc4"/>
                <path d="M54 24 L50 9 L43 21 Z" fill="#c95b2b"/>
                <path d="M51 22 L49 13 L45 21 Z" fill="#f4dcc4"/>
                <path d="M23 30 Q25 19 40 19 Q55 19 57 30 Q54 42 40 44 Q26 42 23 30 Z" fill="#d96b34"/>
                <path d="M24 31 Q32 32 40 43 Q30 41 24 31 Z" fill="#f6efe6"/>
                <path d="M56 31 Q48 32 40 43 Q50 41 56 31 Z" fill="#f6efe6"/>
                <circle cx="34" cy="29" r="2.1" fill="#231a15"/>
                <circle cx="46" cy="29" r="2.1" fill="#231a15"/>
                <ellipse cx="40" cy="38" rx="3" ry="2.1" fill="#2b211c"/>
            </svg>
        }.into_any(),
        "owl" => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M27 72 L32 69 L37 72 M43 72 L48 69 L53 72" fill="none" stroke="#d99438" stroke-width="2.6" stroke-linecap="round"/>
                <ellipse cx="40" cy="50" rx="19" ry="21" fill="#52607a"/>
                <ellipse cx="40" cy="54" rx="12" ry="13.5" fill="#d7dce3"/>
                <path d="M22 44 Q18 56 26 63 Q27 52 22 44 Z" fill="#3f4b63"/>
                <path d="M58 44 Q62 56 54 63 Q53 52 58 44 Z" fill="#3f4b63"/>
                <path d="M27 24 L30 12 L37 21 Z" fill="#46536b"/>
                <path d="M53 24 L50 12 L43 21 Z" fill="#46536b"/>
                <circle cx="33" cy="32" r="6.8" fill="#f2f4f7"/>
                <circle cx="47" cy="32" r="6.8" fill="#f2f4f7"/>
                <circle cx="33" cy="32" r="3" fill="#d89b32"/>
                <circle cx="47" cy="32" r="3" fill="#d89b32"/>
                <circle cx="33" cy="32" r="1.6" fill="#1d222b"/>
                <circle cx="47" cy="32" r="1.6" fill="#1d222b"/>
                <path d="M37 36.5 L43 36.5 L40 42 Z" fill="#d99438"/>
                <path d="M34 52 Q37 54 40 52 Q43 54 46 52 M36 58 Q40 60 44 58" fill="none" stroke="#9aa5b4" stroke-width="1.4" stroke-linecap="round"/>
            </svg>
        }.into_any(),
        _ => view! {
            <svg viewBox="0 0 80 80" width="60" height="60" aria-hidden="true">
                <path d="M27 55 L32 72 H48 L53 55 Z" fill="#c77e56" stroke="#9c5e3c" stroke-width="1.3"/>
                <rect x="24" y="51" width="32" height="6" rx="2.5" fill="#d48d65" stroke="#9c5e3c" stroke-width="1.2"/>
                <path d="M40 51 V28" stroke="#2d5a43" stroke-width="3.6" stroke-linecap="round"/>
                <path d="M40 28 C30 14, 15 17, 19 30 C27 29, 34 29, 40 28 Z" fill="#6da588"/>
                <path d="M40 28 C50 14, 65 17, 61 30 C53 29, 46 29, 40 28 Z" fill="#528c6e"/>
                <circle cx="40" cy="40" r="13.5" fill="#2d5a43"/>
                <circle cx="35" cy="39" r="2.2" fill="#f7f6f2"/>
                <circle cx="45" cy="39" r="2.2" fill="#f7f6f2"/>
                <path d="M35.5 44 Q40 47.5 44.5 44" fill="none" stroke="#f7f6f2" stroke-width="2" stroke-linecap="round"/>
                <path d="M26 42 Q20 39 18 35" fill="none" stroke="#528c6e" stroke-width="3" stroke-linecap="round"/>
                <path d="M54 42 Q60 39 62 35" fill="none" stroke="#528c6e" stroke-width="3" stroke-linecap="round"/>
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
    #[allow(unused_variables)]
    let (motion_3d, set_motion_3d) = signal("none".to_string());
    #[allow(unused_variables)]
    let (anim_speed, set_anim_speed) = signal("1.0".to_string());
    #[allow(unused_variables)]
    let (anim_scale, set_anim_scale) = signal("1.0".to_string());
    let rig_canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    #[allow(unused_variables)]
    let (auto_rig, set_auto_rig) = signal(Option::<crate::auto_rig::RigJoints>::None);
    #[allow(unused_variables)]
    let (rig_enabled, set_rig_enabled) = signal(true);
    #[allow(unused_variables)]
    let (rig_action, set_rig_action) = signal(crate::auto_rig::RigAction::Wave);

    #[cfg(feature = "hydrate")]
    {
        let img_cache = StoredValue::new_local(Option::<(String, web_sys::HtmlImageElement)>::None);
        let phase_val = StoredValue::new_local(0.0_f64);
        Effect::new(move |_| {
            let is_vis = visible.get();
            if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                let on = s
                    .get_item("yc_wellness_autorig_on")
                    .ok()
                    .flatten()
                    .map(|v| v != "0")
                    .unwrap_or(true);
                set_rig_enabled.set(on);
                if let Ok(Some(raw)) = s.get_item("yc_wellness_autorig_v1") {
                    set_auto_rig.set(serde_json::from_str(&raw).ok());
                }
                if let Ok(Some(act)) = s.get_item("yc_wellness_rig_action") {
                    set_rig_action.set(crate::auto_rig::RigAction::from_str_lossy(&act));
                }
            }
            if !is_vis {
                return;
            }
            if let Some(url) = custom_img.get() {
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
            }
            let handle = set_interval_with_handle(
                move || {
                    if !visible.get_untracked()
                        || character.get_untracked() != "custom"
                        || !rig_enabled.get_untracked()
                    {
                        return;
                    }
                    let Some(win) = web_sys::window() else {
                        return;
                    };
                    if let Some(doc) = win.document() {
                        if js_sys::Reflect::get(&doc, &"hidden".into())
                            .ok()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false)
                        {
                            return;
                        }
                    }
                    let reduced = win
                        .match_media("(prefers-reduced-motion: reduce)")
                        .ok()
                        .flatten()
                        .map(|m| m.matches())
                        .unwrap_or(false);
                    let Some(canvas) = rig_canvas_ref.get_untracked() else {
                        return;
                    };
                    let Some(rig) = auto_rig.get_untracked() else {
                        return;
                    };
                    let Some((_, img)) = img_cache.try_get_value().flatten() else {
                        return;
                    };
                    if !img.complete() || img.natural_width() == 0 {
                        return;
                    }
                    let spd = anim_speed
                        .get_untracked()
                        .parse::<f64>()
                        .unwrap_or(1.0)
                        .clamp(0.4, 2.5);
                    let p = phase_val.try_get_value().unwrap_or(0.0);
                    let next = if reduced {
                        0.0
                    } else {
                        (p + 0.085 * spd) % std::f64::consts::TAU
                    };
                    phase_val.set_value(next);
                    crate::auto_rig::render_rigged_frame(
                        &canvas,
                        &img,
                        &rig,
                        rig_action.get_untracked(),
                        next,
                        false,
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
                        set_custom_img.set(
                            s.get_item("yc_wellness_custom_img")
                                .ok()
                                .flatten()
                                .filter(|v| !v.is_empty()),
                        );
                        set_custom_path.set(
                            s.get_item("yc_wellness_custom_path")
                                .ok()
                                .flatten()
                                .filter(|v| !v.is_empty()),
                        );
                        if let Some(m) = s.get_item("yc_wellness_3d").ok().flatten() {
                            set_motion_3d.set(m);
                        }
                        if let Some(sp) = s.get_item("yc_wellness_speed").ok().flatten() {
                            set_anim_speed.set(sp);
                        }
                        if let Some(sc) = s.get_item("yc_wellness_scale").ok().flatten() {
                            set_anim_scale.set(sc);
                        }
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
                        set_custom_img.set(
                            s.get_item("yc_wellness_custom_img")
                                .ok()
                                .flatten()
                                .filter(|v| !v.is_empty()),
                        );
                        set_custom_path.set(
                            s.get_item("yc_wellness_custom_path")
                                .ok()
                                .flatten()
                                .filter(|v| !v.is_empty()),
                        );
                        if let Some(m) = s.get_item("yc_wellness_3d").ok().flatten() {
                            set_motion_3d.set(m);
                        }
                        if let Some(sp) = s.get_item("yc_wellness_speed").ok().flatten() {
                            set_anim_speed.set(sp);
                        }
                        if let Some(sc) = s.get_item("yc_wellness_scale").ok().flatten() {
                            set_anim_scale.set(sc);
                        }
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
                data-3d=move || motion_3d.get()
                data-state=move || prompts[prompt_idx.get()].3
                style=move || {
                    let mut css = format!(
                        "--yc-anim-speed:{}s;--yc-anim-scale:{};",
                        2.0 / anim_speed.get().parse::<f32>().unwrap_or(1.0).clamp(0.4, 2.5),
                        anim_scale.get().parse::<f32>().unwrap_or(1.0).clamp(0.75, 1.5),
                    );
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
                        css.push_str(&format!("--yc-path-x1:{x1};--yc-path-y1:{y1};--yc-path-x2:{x2};--yc-path-y2:{y2};"));
                    }
                    css
                }
                role="status"
                aria-live="polite"
            >
                <div class="yc-companion-avatar" aria-hidden="true">
                    {move || {
                        if character.get() == "custom" {
                            if rig_enabled.get() && auto_rig.get().is_some() {
                                return view! {
                                    <canvas
                                        node_ref=rig_canvas_ref
                                        width="96"
                                        height="96"
                                        style="width:56px;height:56px;display:block;object-fit:contain"
                                    ></canvas>
                                }.into_any();
                            }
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
                                <a href="/Today.rs" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| set_visible.set(false)>"Check in"</a>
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

/// Progressive Web App controls:
/// - Offline status indicator (distinguishes cached/previously loaded views from live server data)
/// - Non-disruptive Service Worker update banner (waits for explicit user click so timers/edits aren't lost)
/// - Clean "Install YearCraft" prompt (native prompt on Chrome/Edge/Samsung + manual hint on iOS Safari;
///   hidden when already installed or after the user declines)
#[component]
pub fn PwaBanner() -> impl IntoView {
    let is_offline = RwSignal::new(false);
    let update_ready = RwSignal::new(false);
    let install_ready = RwSignal::new(false);
    let ios_hint = RwSignal::new(false);
    let dismissed = RwSignal::new(false);

    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::{closure::Closure, JsCast};
        Effect::new(move |_| {
            let Some(win) = web_sys::window() else {
                return;
            };
            is_offline.set(!win.navigator().on_line());

            // Respect user's previous decline.
            let was_declined = win
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item("yc_install_dismissed").ok().flatten())
                .map(|v| v == "1")
                .unwrap_or(false);
            if was_declined {
                dismissed.set(true);
            }

            // Detect already-installed standalone mode.
            let standalone = win
                .match_media("(display-mode: standalone)")
                .ok()
                .flatten()
                .map(|m| m.matches())
                .unwrap_or(false)
                || js_sys::Reflect::get(&win.navigator(), &"standalone".into())
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

            if !standalone && !was_declined {
                if let Ok(prompt) = js_sys::Reflect::get(&win, &"__ycInstallPrompt".into()) {
                    if !prompt.is_null() && !prompt.is_undefined() {
                        install_ready.set(true);
                    }
                }
                let ua = win.navigator().user_agent().unwrap_or_default();
                let is_ios = (ua.contains("iPhone") || ua.contains("iPad") || ua.contains("iPod"))
                    && !ua.contains("CriOS")
                    && !ua.contains("FxiOS");
                if is_ios {
                    ios_hint.set(true);
                }
            }

            if let Ok(waiting) = js_sys::Reflect::get(&win, &"__ycSwWaiting".into()) {
                if !waiting.is_null() && !waiting.is_undefined() {
                    update_ready.set(true);
                }
            }

            let on_offline = Closure::<dyn FnMut()>::new(move || is_offline.set(true));
            let on_online = Closure::<dyn FnMut()>::new(move || is_offline.set(false));
            let on_install_ready = Closure::<dyn FnMut()>::new(move || {
                if !dismissed.get_untracked() {
                    install_ready.set(true);
                }
            });
            let on_installed = Closure::<dyn FnMut()>::new(move || {
                install_ready.set(false);
                ios_hint.set(false);
            });
            let on_sw_update = Closure::<dyn FnMut()>::new(move || update_ready.set(true));

            let _ = win
                .add_event_listener_with_callback("offline", on_offline.as_ref().unchecked_ref());
            let _ =
                win.add_event_listener_with_callback("online", on_online.as_ref().unchecked_ref());
            let _ = win.add_event_listener_with_callback(
                "yc-install-ready",
                on_install_ready.as_ref().unchecked_ref(),
            );
            let _ = win.add_event_listener_with_callback(
                "yc-installed",
                on_installed.as_ref().unchecked_ref(),
            );
            let _ = win.add_event_listener_with_callback(
                "yc-sw-update",
                on_sw_update.as_ref().unchecked_ref(),
            );
            on_offline.forget();
            on_online.forget();
            on_install_ready.forget();
            on_installed.forget();
            on_sw_update.forget();
        });
    }

    let trigger_install = move |_| {
        #[cfg(feature = "hydrate")]
        {
            if let Some(win) = web_sys::window() {
                if let Ok(prompt_val) = js_sys::Reflect::get(&win, &"__ycInstallPrompt".into()) {
                    if let Ok(prompt_fn) = js_sys::Reflect::get(&prompt_val, &"prompt".into()) {
                        if let Some(f) =
                            wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&prompt_fn)
                        {
                            let _ = f.call0(&prompt_val);
                        }
                    }
                    let _ = js_sys::Reflect::set(
                        &win,
                        &"__ycInstallPrompt".into(),
                        &wasm_bindgen::JsValue::NULL,
                    );
                }
            }
        }
        install_ready.set(false);
    };

    let dismiss_install = move |_| {
        dismissed.set(true);
        install_ready.set(false);
        ios_hint.set(false);
        #[cfg(feature = "hydrate")]
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = s.set_item("yc_install_dismissed", "1");
        }
    };

    let apply_update = move |_| {
        #[cfg(feature = "hydrate")]
        {
            if let Some(win) = web_sys::window() {
                if let Ok(waiting) = js_sys::Reflect::get(&win, &"__ycSwWaiting".into()) {
                    if let Ok(post_msg) = js_sys::Reflect::get(&waiting, &"postMessage".into()) {
                        if let Some(f) =
                            wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&post_msg)
                        {
                            let msg = js_sys::Object::new();
                            let _ =
                                js_sys::Reflect::set(&msg, &"type".into(), &"SKIP_WAITING".into());
                            let _ = f.call1(&waiting, &msg);
                        }
                    }
                }
                let _ = win.location().reload();
            }
        }
        update_ready.set(false);
    };

    view! {
        <Show when=move || is_offline.get()>
            <div class="yc-offline-pill" role="status" aria-live="polite">
                "Offline — showing previously loaded data. Changes requiring sync wait until you reconnect."
            </div>
        </Show>

        <Show when=move || update_ready.get()>
            <aside class="yc-pwa-banner" role="status" aria-live="polite">
                <div>
                    <strong>"Update ready"</strong>
                    <span class="yc-subtle">" — reload when you finish any active timer or unsaved edit."</span>
                </div>
                <div class="yc-row" style="gap:6px">
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=apply_update>"Update now"</button>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| update_ready.set(false)>"Later"</button>
                </div>
            </aside>
        </Show>

        <Show when=move || !dismissed.get() && (install_ready.get() || ios_hint.get())>
            <aside class="yc-pwa-banner" role="region" aria-label="Install YearCraft">
                <div class="yc-row" style="gap:10px;min-width:0">
                    <img src="/icons/icon-192.png" alt="" width="32" height="32" style="border-radius:8px;flex-shrink:0"/>
                    <div style="min-width:0">
                        <strong>"Install YearCraft"</strong>
                        <p class="yc-subtle" style="font-size:0.78rem">
                            {move || if ios_hint.get() && !install_ready.get() {
                                "On iOS Safari, tap Share → Add to Home Screen for full-screen launch."
                            } else {
                                "Launch directly from your home screen or desktop app launcher."
                            }}
                        </p>
                    </div>
                </div>
                <div class="yc-row" style="gap:6px;flex-shrink:0">
                    <Show when=move || install_ready.get()>
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=trigger_install>"Install"</button>
                    </Show>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=dismiss_install>"Not now"</button>
                </div>
            </aside>
        </Show>
    }
}
