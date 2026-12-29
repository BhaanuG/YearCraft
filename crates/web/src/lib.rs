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
    CalendarPage, ContentPage, FinancesPage, GoalDetailPage, GoalsPage, HealthPage, HomePage,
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

    /// Clean URL-safe Title-Case username slug for signed-in routes (`/PageName/{username}/2027`).
    pub fn username_slug(&self) -> String {
        let raw = self.display_name.get();
        let cleaned: String = raw
            .trim()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let collapsed: Vec<&str> = cleaned.split('-').filter(|s| !s.is_empty()).collect();
        if collapsed.is_empty() {
            return self
                .user_id
                .get()
                .map(|id| id.to_string().chars().take(8).collect())
                .unwrap_or_else(|| "User".to_string());
        }
        collapsed
            .into_iter()
            .map(|word| {
                let mut ch = word.chars();
                match ch.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(&ch.as_str().to_lowercase());
                        out
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join("-")
    }

    /// Current planner path suffix: `2027/{MonthName}/{Day}` (e.g. `2027/December/29`).
    pub fn date_path_suffix() -> String {
        let now = chrono::Local::now().date_naive();
        format!("2027/{}/{}", now.format("%B"), now.format("%d"))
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
                <link rel="icon" type="image/svg+xml" href="/favicon.svg"/>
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
                            // Primary Title-Case routes (canonical)
                            <Route path=StaticSegment("") view=HomePage/>
                            <Route path=StaticSegment("Home") view=HomePage/>
                            <Route path=StaticSegment("Today") view=TodayPage/>
                            <Route path=StaticSegment("Sign-In") view=SignInPage/>
                            <Route path=StaticSegment("Sign-Up") view=SignUpPage/>
                            <Route path=StaticSegment("Calendar") view=CalendarPage/>
                            <Route path=(StaticSegment("Calendar"), StaticSegment("Events"), StaticSegment("New")) view=CalendarPage/>
                            <Route path=StaticSegment("Health") view=HealthPage/>
                            <Route path=(StaticSegment("Health"), StaticSegment("Workouts")) view=HealthPage/>
                            <Route path=(StaticSegment("Health"), StaticSegment("Meals")) view=HealthPage/>
                            <Route path=StaticSegment("Goals") view=GoalsPage/>
                            <Route path=(StaticSegment("Goals"), StaticSegment("New")) view=GoalsPage/>
                            <Route path=(StaticSegment("Goals"), ParamSegment("id")) view=GoalDetailPage/>
                            <Route path=StaticSegment("Finances") view=FinancesPage/>
                            <Route path=(StaticSegment("Finances"), StaticSegment("Transactions")) view=FinancesPage/>
                            <Route path=(StaticSegment("Finances"), StaticSegment("Savings")) view=FinancesPage/>
                            <Route path=StaticSegment("Content") view=ContentPage/>
                            <Route path=(StaticSegment("Content"), StaticSegment("New")) view=ContentPage/>
                            <Route path=StaticSegment("Vision-Board") view=VisionBoardPage/>
                            <Route path=StaticSegment("Year-In-Dots") view=YearInDotsPage/>
                            <Route path=StaticSegment("Monthly-Reset") view=MonthlyResetPage/>
                            <Route path=StaticSegment("Settings") view=SettingsPage/>
                            <Route path=(StaticSegment("Settings"), StaticSegment("Profile")) view=SettingsPage/>
                            <Route path=(StaticSegment("Settings"), StaticSegment("Appearance")) view=SettingsPage/>
                            <Route path=(StaticSegment("Settings"), StaticSegment("Security")) view=SettingsPage/>

                            // Signed-in dated per-user routes: /PageName/:username/2027/:month/:day
                            <Route path=(StaticSegment("Today"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=TodayPage/>
                            <Route path=(StaticSegment("Home"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=HomePage/>
                            <Route path=(StaticSegment("Calendar"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=CalendarPage/>
                            <Route path=(StaticSegment("Health"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=HealthPage/>
                            <Route path=(StaticSegment("Goals"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=GoalsPage/>
                            <Route path=(StaticSegment("Finances"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=FinancesPage/>
                            <Route path=(StaticSegment("Content"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=ContentPage/>
                            <Route path=(StaticSegment("Vision-Board"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=VisionBoardPage/>
                            <Route path=(StaticSegment("Year-In-Dots"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=YearInDotsPage/>
                            <Route path=(StaticSegment("Monthly-Reset"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=MonthlyResetPage/>
                            <Route path=(StaticSegment("Settings"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=SettingsPage/>

                            // Signed-in per-user routes: /PageName/:username/:section (e.g. /Today/Bhaanu/2027)
                            <Route path=(StaticSegment("Today"), ParamSegment("username"), ParamSegment("section")) view=TodayPage/>
                            <Route path=(StaticSegment("Home"), ParamSegment("username"), ParamSegment("section")) view=TodayPage/>
                            <Route path=(StaticSegment("Calendar"), ParamSegment("username"), ParamSegment("section")) view=CalendarPage/>
                            <Route path=(StaticSegment("Health"), ParamSegment("username"), ParamSegment("section")) view=HealthPage/>
                            <Route path=(StaticSegment("Goals"), ParamSegment("username"), ParamSegment("section")) view=GoalsPage/>
                            <Route path=(StaticSegment("Finances"), ParamSegment("username"), ParamSegment("section")) view=FinancesPage/>
                            <Route path=(StaticSegment("Content"), ParamSegment("username"), ParamSegment("section")) view=ContentPage/>
                            <Route path=(StaticSegment("Vision-Board"), ParamSegment("username"), ParamSegment("section")) view=VisionBoardPage/>
                            <Route path=(StaticSegment("Year-In-Dots"), ParamSegment("username"), ParamSegment("section")) view=YearInDotsPage/>
                            <Route path=(StaticSegment("Monthly-Reset"), ParamSegment("username"), ParamSegment("section")) view=MonthlyResetPage/>
                            <Route path=(StaticSegment("Settings"), ParamSegment("username"), ParamSegment("section")) view=SettingsPage/>

                            // User-scoped Title-Case routes
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Today")) view=TodayPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Calendar")) view=CalendarPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Goals")) view=GoalsPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Finances")) view=FinancesPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Health")) view=HealthPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Content")) view=ContentPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Vision-Board")) view=VisionBoardPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Year-In-Dots")) view=YearInDotsPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Monthly-Reset")) view=MonthlyResetPage/>
                            <Route path=(StaticSegment("U"), ParamSegment("user_id"), StaticSegment("Settings")) view=SettingsPage/>

                            // Lowercase compatibility aliases
                            <Route path=StaticSegment("signin") view=SignInPage/>
                            <Route path=StaticSegment("signup") view=SignUpPage/>
                            <Route path=StaticSegment("today") view=TodayPage/>
                            <Route path=StaticSegment("calendar") view=CalendarPage/>
                            <Route path=StaticSegment("health") view=HealthPage/>
                            <Route path=StaticSegment("goals") view=GoalsPage/>
                            <Route path=(StaticSegment("goals"), ParamSegment("id")) view=GoalDetailPage/>
                            <Route path=StaticSegment("finances") view=FinancesPage/>
                            <Route path=StaticSegment("content") view=ContentPage/>
                            <Route path=StaticSegment("vision-board") view=VisionBoardPage/>
                            <Route path=StaticSegment("year-in-dots") view=YearInDotsPage/>
                            <Route path=StaticSegment("monthly-reset") view=MonthlyResetPage/>
                            <Route path=StaticSegment("settings") view=SettingsPage/>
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
