use crate::{api, AuthState};
use leptos::prelude::*;
use leptos_router::components::A;
use serde::Deserialize;
use uuid::Uuid;
use yearcraft_shared::{LoginRequest, RegisterRequest, UserPreferences};

/// Reusable frosted-glass container card.
#[component]
pub fn GlassCard(#[prop(optional, into)] class: String, children: Children) -> impl IntoView {
    view! {
        <section class=format!("yc-glass {}", class)>
            {children()}
        </section>
    }
}

/// Primary navigation sidebar (sticky on desktop, bottom bar on mobile).
#[component]
pub fn Sidebar() -> impl IntoView {
    let auth = expect_context::<AuthState>();

    let nav_items = [
        ("/", "Today"),
        ("/calendar", "Calendar"),
        ("/health", "Health"),
        ("/goals", "Goals"),
        ("/finances", "Finances"),
        ("/content", "Content"),
        ("/vision-board", "Vision Board"),
        ("/year-in-dots", "Year in Dots"),
        ("/monthly-reset", "Monthly Reset"),
        ("/settings", "Settings"),
    ];

    let on_logout = move |_| {
        api::spawn(async move {
            let _ = api::send_empty("POST", "/api/auth/logout").await;
            auth.user_id.set(None);
            auth.display_name.set(String::new());
            auth.show_toast("Signed out securely.");
        });
    };

    view! {
        <aside class="yc-glass yc-sidebar" aria-label="Primary Navigation">
            <div class="yc-brand">
                <div class="yc-brand-name">"Year Craft"</div>
                <div class="yc-brand-meta">
                    <span class="yc-brand-year">"2027"</span>
                </div>
            </div>
            {nav_items
                .into_iter()
                .map(|(href, label)| {
                    view! {
                        <A href=href attr:class="yc-nav-link">
                            <span>{label}</span>
                        </A>
                    }
                })
                .collect_view()}
            <div class="yc-sidebar-footer">
                <Show
                    when=move || auth.user_id.get().is_some()
                    fallback=move || {
                        view! {
                            <button
                                type="button"
                                class="yc-btn yc-btn-primary yc-full-btn"
                                on:click=move |_| auth.auth_modal_open.set(true)
                            >
                                "Sign in / Register"
                            </button>
                        }
                    }
                >
                    <div class="yc-account-chip">
                        <span class="yc-muted yc-ellipsis">
                            {move || {
                                let name = auth.display_name.get();
                                if name.trim().is_empty() {
                                    "Cloud synced".to_string()
                                } else {
                                    name
                                }
                            }}
                        </span>
                        <button
                            type="button"
                            class="yc-btn yc-btn-sm"
                            on:click=on_logout
                        >
                            "Sign out"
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

/// Accessible authentication modal for signing in or creating a Year Craft account.
#[component]
pub fn AuthModal() -> impl IntoView {
    let auth = expect_context::<AuthState>();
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
                    auth.show_toast(if reg {
                        "Account created — synced with Neon PostgreSQL."
                    } else {
                        "Welcome back — workspace synced."
                    });
                }
                Err(e) => {
                    set_error_msg.set(Some(e));
                }
            }
            set_submitting.set(false);
        });
    };

    view! {
        <Show when=move || auth.auth_modal_open.get()>
            <div class="yc-modal-backdrop" role="dialog" aria-modal="true" aria-label="Account sign in">
                <div class="yc-glass yc-modal-card">
                    <div class="yc-card-header">
                        <h2>{move || if is_register.get() { "Create your account" } else { "Sign in to Year Craft" }}</h2>
                        <button
                            type="button"
                            class="yc-icon-btn"
                            aria-label="Close modal"
                            on:click=move |_| auth.auth_modal_open.set(false)
                        >"×"</button>
                    </div>
                    <p class="yc-muted">
                        "Your tasks, habits, goals, journal, and finances are encrypted in transit and stored strictly under your account in Neon PostgreSQL."
                    </p>
                    <div class="yc-tabs yc-spacer-top">
                        <button
                            type="button"
                            class=move || if !is_register.get() { "yc-tab active" } else { "yc-tab" }
                            on:click=move |_| { set_is_register.set(false); set_error_msg.set(None); }
                        >"Sign in"</button>
                        <button
                            type="button"
                            class=move || if is_register.get() { "yc-tab active" } else { "yc-tab" }
                            on:click=move |_| { set_is_register.set(true); set_error_msg.set(None); }
                        >"Create account"</button>
                    </div>
                    <form class="yc-stack yc-spacer-top" on:submit=on_submit>
                        <Show when=move || is_register.get()>
                            <input
                                type="text"
                                class="yc-input"
                                placeholder="Display name"
                                prop:value=display_name
                                on:input=move |ev| set_display_name.set(event_target_value(&ev))
                            />
                        </Show>
                        <input
                            type="email"
                            class="yc-input"
                            placeholder="Email address"
                            required
                            prop:value=email
                            on:input=move |ev| set_email.set(event_target_value(&ev))
                        />
                        <input
                            type="password"
                            class="yc-input"
                            placeholder="Password (10+ characters)"
                            required
                            prop:value=password
                            on:input=move |ev| set_password.set(event_target_value(&ev))
                        />
                        <Show when=move || error_msg.get().is_some()>
                            <div class="yc-error-box" role="alert">
                                {move || error_msg.get().unwrap_or_default()}
                            </div>
                        </Show>
                        <button type="submit" class="yc-btn yc-btn-primary" disabled=submitting>
                            {move || if submitting.get() {
                                "Please wait..."
                            } else if is_register.get() {
                                "Create account"
                            } else {
                                "Sign in"
                            }}
                        </button>
                    </form>
                </div>
            </div>
        </Show>
    }
}
