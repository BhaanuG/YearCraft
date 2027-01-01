//! Dedicated Sign Up page (/signup) with Google (Gmail), GitHub, Apple & email registration.

use super::{signin::oauth_buttons, AuthDone, AuthMePayload};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
#[component]
pub fn SignUpPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = leptos_router::hooks::use_navigate();
    let (display_name, set_display_name) = signal(String::new());
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (submitting, set_submitting) = signal(false);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);
        let dn = display_name.get().trim().to_string();
        let em = email.get().trim().to_string();
        let pw = password.get();
        if pw.len() < 10 {
            set_error_msg.set(Some("Password must be at least 10 characters.".into()));
            return;
        }
        set_submitting.set(true);
        let nav = navigate.clone();
        api::spawn(async move {
            let body = yearcraft_shared::RegisterRequest {
                email: em,
                password: pw,
                display_name: if dn.is_empty() { None } else { Some(dn) },
            };
            match api::send_json::<_, AuthDone>("POST", "/api/auth/register", &body).await {
                Ok(_) => {
                    if let Ok(me) = api::get_json::<AuthMePayload>("/api/auth/me").await {
                        let uid = me.user_id;
                        auth.user_id.set(Some(uid));
                        if let Some(prefs) = me.preferences {
                            auth.apply_prefs(prefs);
                        }
                        auth.show_toast("Your personal workspace is ready.");
                        nav("/Home", Default::default());
                    } else {
                        nav("/Home", Default::default());
                    }
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_submitting.set(false);
        });
    };

    view! {
        <div class="yc-auth-page">
            <a href="/Home.rs" class="yc-btn yc-btn-sm yc-btn-ghost" style="margin-bottom:12px">"← Back to Home"</a>
            <Card>
                <div class="yc-eyebrow">"Start your 2027"</div>
                <h1 class="yc-mt-1">"Create your account"</h1>
                <p class="yc-muted yc-mt-1">"Sign up with Gmail, GitHub, or any email address."</p>
                <div class="yc-mt-3">
                    {oauth_buttons(set_error_msg, "Sign up")}
                </div>
                <div class="yc-divider"><span>"or register with email"</span></div>
                <form class="yc-stack" on:submit=on_submit>
                    <input aria-label="Your name" autocomplete="name" type="text" class="yc-input" placeholder="Your name" prop:value=display_name on:input=move |ev| set_display_name.set(event_target_value(&ev))/>
                    <input aria-label="Email address" autocomplete="username" type="email" class="yc-input" placeholder="Email or Gmail address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                    <input aria-label="Password" autocomplete="new-password" type="password" class="yc-input" placeholder="Password (10+ characters)" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                    <Show when=move || error_msg.get().is_some()>
                        <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                    </Show>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                        {move || if submitting.get() { "Creating account..." } else { "Create account" }}
                    </button>
                </form>
                <p class="yc-subtle yc-mt-3" style="text-align:center">
                    "Already have an account? "
                    <a href="/Sign-In.rs" style="color:var(--yc-accent);font-weight:600;text-decoration:none">"Sign in"</a>
                </p>
            </Card>
        </div>
    }
}
