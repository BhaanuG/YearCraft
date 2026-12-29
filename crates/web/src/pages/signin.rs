//! Dedicated Sign In page (/signin) with Google (Gmail), GitHub, Apple & email sign-in.

use super::{AuthDone, AuthMePayload};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
pub(crate) fn oauth_buttons(
    set_err: WriteSignal<Option<String>>,
    action_label: &'static str,
) -> impl IntoView {
    let start_oauth = move |provider: &'static str| {
        set_err.set(None);
        api::spawn(async move {
            match api::get_json::<serde_json::Value>(&format!("/api/auth/oauth/{provider}")).await {
                Ok(_) => {}
                Err(msg) => set_err.set(Some(msg)),
            }
        });
    };

    view! {
        <div class="yc-stack" style="gap:8px">
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("google")>
                <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
                    <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
                    <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
                    <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l3.66-2.84z"/>
                    <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/>
                </svg>
                <span>{format!("{action_label} with Google")}</span>
            </button>
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("github")>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0 1 12 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0 0 22 12.017C22 6.484 17.522 2 12 2z"/>
                </svg>
                <span>{format!("{action_label} with GitHub")}</span>
            </button>
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("apple")>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M18.71 19.5c-.83 1.24-1.71 2.45-3.05 2.47-1.34.03-1.77-.79-3.29-.79-1.53 0-2 .77-3.27.82-1.31.05-2.3-1.32-3.14-2.53C4.25 17 2.94 12.45 4.7 9.39c.87-1.52 2.43-2.48 4.12-2.51 1.28-.02 2.5.87 3.29.87.78 0 2.26-1.07 3.81-.91.65.03 2.47.26 3.64 1.98-.09.06-2.17 1.28-2.15 3.81.03 3.02 2.65 4.03 2.68 4.04-.03.07-.42 1.44-1.38 2.83M15.97 6.33c.64-.78 1.08-1.86.96-2.94-.93.04-2.06.62-2.72 1.4-.58.68-1.1 1.79-.96 2.84 1.04.08 2.08-.52 2.72-1.3z"/>
                </svg>
                <span>{format!("{action_label} with Apple")}</span>
            </button>
        </div>
    }
}

#[component]
pub fn SignInPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = leptos_router::hooks::use_navigate();
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (submitting, set_submitting) = signal(false);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);
        let em = email.get().trim().to_string();
        let pw = password.get();
        if em.is_empty() || pw.is_empty() {
            set_error_msg.set(Some("Please enter your email and password.".into()));
            return;
        }
        set_submitting.set(true);
        let nav = navigate.clone();
        api::spawn(async move {
            let body = yearcraft_shared::LoginRequest {
                email: em,
                password: pw,
            };
            match api::send_json::<_, AuthDone>("POST", "/api/auth/login", &body).await {
                Ok(_) => {
                    if let Ok(me) = api::get_json::<AuthMePayload>("/api/auth/me").await {
                        let uid = me.user_id;
                        auth.user_id.set(Some(uid));
                        auth.apply_prefs(me.preferences);
                        auth.show_toast("Welcome back to YearCraft.");
                        let slug = auth.username_slug();
                        nav(
                            &format!("/Today/{slug}/{}", AuthState::date_path_suffix()),
                            Default::default(),
                        );
                    } else {
                        nav("/", Default::default());
                    }
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_submitting.set(false);
        });
    };

    view! {
        <div class="yc-auth-page">
            <a href="/Home" class="yc-btn yc-btn-sm yc-btn-ghost" style="margin-bottom:12px">"← Back to Home"</a>
            <Card>
                <div class="yc-eyebrow">"Welcome back"</div>
                <h1 class="yc-mt-1">"Sign in to YearCraft"</h1>
                <p class="yc-muted yc-mt-1">"Access your private workspace across every device."</p>
                <div class="yc-mt-3">
                    {oauth_buttons(set_error_msg, "Continue")}
                </div>
                <div class="yc-divider"><span>"or continue with email"</span></div>
                <form class="yc-stack" on:submit=on_submit>
                    <input type="email" class="yc-input" placeholder="Email or Gmail address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                    <input type="password" class="yc-input" placeholder="Password" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                    <Show when=move || error_msg.get().is_some()>
                        <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                    </Show>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                        {move || if submitting.get() { "Signing in..." } else { "Sign in" }}
                    </button>
                </form>
                <p class="yc-subtle yc-mt-3" style="text-align:center">
                    "New to YearCraft? "
                    <a href="/Sign-Up" style="color:var(--yc-accent);font-weight:600;text-decoration:none">"Create an account"</a>
                </p>
            </Card>
        </div>
    }
}
