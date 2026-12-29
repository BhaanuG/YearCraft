//! Leptos frontend application (SSR + WASM hydration) for YearCraft.

pub mod api;
pub mod components;
pub mod pages;

use components::{AuthModal, Card, Sidebar};
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    ParamSegment, StaticSegment,
};
use pages::{
    CalendarPage, ContentPage, FinancesPage, GoalDetailPage, GoalsPage, HealthPage,
    MonthlyResetPage, SettingsPage, SignInPage, SignUpPage, TodayPage, VisionBoardPage,
    YearInDotsPage,
};
#[cfg(feature = "hydrate")]
use serde::Deserialize;
use uuid::Uuid;
use yearcraft_shared::UserPreferences;

#[derive(Clone, Copy)]
pub struct AuthState {
    pub user_id: RwSignal<Option<Uuid>>,
    pub display_name: RwSignal<String>,
    pub year_word: RwSignal<String>,
    pub primary_color: RwSignal<String>,
    pub secondary_color: RwSignal<String>,
    pub theme_mode: RwSignal<String>,
    pub reduced_motion: RwSignal<bool>,
    pub auth_checked: RwSignal<bool>,
    pub auth_modal_open: RwSignal<bool>,
    pub toast: RwSignal<Option<String>>,
}

impl AuthState {
    pub fn new() -> Self {
        Self {
            user_id: RwSignal::new(None),
            display_name: RwSignal::new(String::new()),
            year_word: RwSignal::new("Bloom".to_string()),
            primary_color: RwSignal::new("#e0c3fc".to_string()),
            secondary_color: RwSignal::new("#8ec5fc".to_string()),
            theme_mode: RwSignal::new("light".to_string()),
            reduced_motion: RwSignal::new(false),
            auth_checked: RwSignal::new(false),
            auth_modal_open: RwSignal::new(false),
            toast: RwSignal::new(None),
        }
    }

    pub fn apply_prefs(&self, prefs: UserPreferences) {
        self.display_name.set(prefs.display_name);
        self.year_word.set(if prefs.year_word.trim().is_empty() {
            "Bloom".to_string()
        } else {
            prefs.year_word
        });
        self.primary_color.set(prefs.primary_color);
        self.secondary_color.set(prefs.secondary_color);
        self.theme_mode.set(prefs.theme_mode);
        self.reduced_motion.set(prefs.reduced_motion);
        api::apply_theme_to_dom(
            &self.theme_mode.get_untracked(),
            &self.primary_color.get_untracked(),
            &self.secondary_color.get_untracked(),
            self.reduced_motion.get_untracked(),
        );
    }

    pub fn show_toast(&self, msg: impl Into<String>) {
        self.toast.set(Some(msg.into()));
    }
}

impl Default for AuthState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "hydrate")]
#[derive(Deserialize)]
struct MeResponse {
    user_id: Uuid,
    preferences: UserPreferences,
}

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    let auth = AuthState::new();
    provide_context(auth);

    // Check active HttpOnly session on client load.
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        api::spawn(async move {
            match api::get_json::<MeResponse>("/api/auth/me").await {
                Ok(me) => {
                    auth.user_id.set(Some(me.user_id));
                    auth.apply_prefs(me.preferences);
                }
                Err(_) => {
                    auth.user_id.set(None);
                }
            }
            auth.auth_checked.set(true);
        });
    });

    // Keep DOM theme attributes synchronized with reactive signals.
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        let mode = auth.theme_mode.get();
        let c1 = auth.primary_color.get();
        let c2 = auth.secondary_color.get();
        let rm = auth.reduced_motion.get();
        api::apply_theme_to_dom(&mode, &c1, &c2, rm);
    });

    view! {
        <Stylesheet id="leptos" href="/pkg/yearcraft-web.css"/>
        <Title text="YearCraft — Personal Life Planner"/>
        <Router>
            <div class="yc-shell">
                <Sidebar/>
                <main class="yc-workspace">
                    <div class="yc-container yc-container-wide">
                        <Show when=move || auth.toast.get().is_some()>
                            <div class="yc-toast" role="status">
                                <span>{move || auth.toast.get().unwrap_or_default()}</span>
                                <button
                                    type="button"
                                    class="yc-icon-btn"
                                    aria-label="Dismiss notification"
                                    on:click=move |_| auth.toast.set(None)
                                >"×"</button>
                            </div>
                        </Show>
                        <Show when=move || auth.auth_checked.get() && auth.user_id.get().is_none()>
                            <div class="yc-guest-bar" role="note">
                                <span>"You're viewing a preview. Sign in to save your plans, habits, journal, and finances."</span>
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm yc-btn-primary"
                                    on:click=move |_| auth.auth_modal_open.set(true)
                                >"Sign in"</button>
                            </div>
                        </Show>
                        <Routes fallback=|| view! { <Card><h2>"Page not found"</h2><p class="yc-muted">"We couldn't find that page."</p></Card> }>
                            // Dedicated authentication routes
                            <Route path=StaticSegment("signin") view=SignInPage/>
                            <Route path=StaticSegment("signup") view=SignUpPage/>

                            // Core module routes
                            <Route path=StaticSegment("") view=TodayPage/>
                            <Route path=StaticSegment("today") view=TodayPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("today")) view=TodayPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("calendar")) view=CalendarPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("goals")) view=GoalsPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("finances")) view=FinancesPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("health")) view=HealthPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("content")) view=ContentPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("vision-board")) view=VisionBoardPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("year-in-dots")) view=YearInDotsPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("monthly-reset")) view=MonthlyResetPage/>
                            <Route path=(StaticSegment("u"), ParamSegment("user_id"), StaticSegment("settings")) view=SettingsPage/>

                            // Calendar feature routes
                            <Route path=StaticSegment("calendar") view=CalendarPage/>
                            <Route path=(StaticSegment("calendar"), StaticSegment("events"), StaticSegment("new")) view=CalendarPage/>

                            // Health feature routes
                            <Route path=StaticSegment("health") view=HealthPage/>
                            <Route path=(StaticSegment("health"), StaticSegment("workouts")) view=HealthPage/>
                            <Route path=(StaticSegment("health"), StaticSegment("meals")) view=HealthPage/>

                            // Goals & individual goal detail routes
                            <Route path=StaticSegment("goals") view=GoalsPage/>
                            <Route path=(StaticSegment("goals"), StaticSegment("new")) view=GoalsPage/>
                            <Route path=(StaticSegment("goals"), ParamSegment("id")) view=GoalDetailPage/>

                            // Finances feature routes
                            <Route path=StaticSegment("finances") view=FinancesPage/>
                            <Route path=(StaticSegment("finances"), StaticSegment("transactions")) view=FinancesPage/>
                            <Route path=(StaticSegment("finances"), StaticSegment("savings")) view=FinancesPage/>

                            // Content & Vision routes
                            <Route path=StaticSegment("content") view=ContentPage/>
                            <Route path=(StaticSegment("content"), StaticSegment("new")) view=ContentPage/>
                            <Route path=StaticSegment("vision-board") view=VisionBoardPage/>

                            // Reflection & Settings routes
                            <Route path=StaticSegment("year-in-dots") view=YearInDotsPage/>
                            <Route path=StaticSegment("monthly-reset") view=MonthlyResetPage/>
                            <Route path=StaticSegment("settings") view=SettingsPage/>
                            <Route path=(StaticSegment("settings"), StaticSegment("profile")) view=SettingsPage/>
                            <Route path=(StaticSegment("settings"), StaticSegment("appearance")) view=SettingsPage/>
                            <Route path=(StaticSegment("settings"), StaticSegment("security")) view=SettingsPage/>
                        </Routes>
                    </div>
                </main>
            </div>
            <AuthModal/>
        </Router>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
