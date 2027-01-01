#![recursion_limit = "256"]

//ge ! Leptos frontend application (SSR + WASM hydration) for YearCraft.

pub mod api;
pub mod auto_rig;
#[cfg(feature = "hydrate")]
mod companion_store;
pub mod components;
pub mod environment;
pub mod pages;
pub mod vault_panel;
pub mod vault_store;

use components::{
    AtmosphericBackdrop, AuthGate, AuthModal, Card, PublicHeader, PwaBanner, Sidebar,
    WellnessCompanion,
};
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    ParamSegment, StaticSegment,
};
use pages::{
    CalendarPage, ContentPage, FinancesPage, FocusPage, GoalDetailPage, GoalsPage, HealthPage,
    HomePage, MonthlyResetPage, SettingsPage, SignInPage, SignUpPage, TodayPage, VisionBoardPage,
    YearInDotsPage,
};
#[cfg(feature = "hydrate")]
use serde::Deserialize;
use uuid::Uuid;
use yearcraft_shared::{PersonalTargets, UserPreferences};

#[derive(Clone, Copy)]
pub struct AuthState {
    pub hidden_modules: RwSignal<Vec<String>>,
    pub user_id: RwSignal<Option<Uuid>>,
    pub display_name: RwSignal<String>,
    pub year_word: RwSignal<String>,
    pub primary_color: RwSignal<String>,
    pub secondary_color: RwSignal<String>,
    pub theme_mode: RwSignal<String>,
    pub scene_preference: RwSignal<String>,
    pub reduced_motion: RwSignal<bool>,
    pub targets: RwSignal<PersonalTargets>,
    pub auth_checked: RwSignal<bool>,
    pub auth_modal_open: RwSignal<bool>,
    pub toast: RwSignal<Option<String>>,
    pub toast_seq: RwSignal<u64>,
}

impl AuthState {
    pub fn new() -> Self {
        Self {
            user_id: RwSignal::new(None),
            display_name: RwSignal::new(String::new()),
            year_word: RwSignal::new("Bloom".to_string()),
            primary_color: RwSignal::new("#e0c3fc".to_string()),
            secondary_color: RwSignal::new("#8ec5fc".to_string()),
            theme_mode: RwSignal::new("system".to_string()),
            scene_preference: RwSignal::new("auto".to_string()),
            reduced_motion: RwSignal::new(false),
            hidden_modules: RwSignal::new(Vec::new()),
            targets: RwSignal::new(PersonalTargets::default()),
            auth_checked: RwSignal::new(false),
            auth_modal_open: RwSignal::new(false),
            toast: RwSignal::new(None),
            toast_seq: RwSignal::new(0),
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
        self.scene_preference
            .set(if prefs.scene_preference.trim().is_empty() {
                "auto".to_string()
            } else {
                prefs.scene_preference
            });
        self.hidden_modules.set(prefs.hidden_home);
        self.reduced_motion.set(prefs.reduced_motion);
        api::apply_theme_to_dom(
            &self.theme_mode.get_untracked(),
            &self.primary_color.get_untracked(),
            &self.secondary_color.get_untracked(),
            self.reduced_motion.get_untracked(),
        );
    }

    pub fn show_toast(&self, msg: impl Into<String>) {
        let next_seq = self.toast_seq.get_untracked().wrapping_add(1);
        self.toast_seq.set(next_seq);
        self.toast.set(Some(msg.into()));
        #[cfg(feature = "hydrate")]
        {
            let toast = self.toast;
            let seq = self.toast_seq;
            set_timeout(
                move || {
                    if seq.get_untracked() == next_seq {
                        toast.set(None);
                    }
                },
                std::time::Duration::from_secs(7),
            );
        }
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
    preferences: Option<UserPreferences>,
}

pub fn shell(options: LeptosOptions) -> impl IntoView {
    let storage = if std::env::var("AUTH_ONLY_MODE")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
    {
        "local"
    } else {
        "server"
    };
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="yc-storage" content=storage/>
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/>
                <meta name="theme-color" content="#2d5a43"/>
                <meta name="mobile-web-app-capable" content="yes"/>
                <meta name="apple-mobile-web-app-capable" content="yes"/>
                <meta name="apple-mobile-web-app-title" content="YearCraft"/>
                <meta name="apple-mobile-web-app-status-bar-style" content="default"/>
                <link rel="manifest" href="/manifest.webmanifest"/>
                <link rel="icon" type="image/svg+xml" href="/favicon.svg"/>
                <link rel="icon" type="image/png" sizes="192x192" href="/icons/icon-192.png"/>
                <link rel="apple-touch-icon" sizes="180x180" href="/icons/apple-touch-icon.png"/>
                <script>{include_str!("vault_idb.js")}</script>
                <script>
                    "window.__ycInstallPrompt=null;window.addEventListener('beforeinstallprompt',e=>{e.preventDefault();window.__ycInstallPrompt=e;window.dispatchEvent(new Event('yc-install-ready'));});window.addEventListener('appinstalled',()=>{window.__ycInstallPrompt=null;window.dispatchEvent(new Event('yc-installed'));});if('serviceWorker' in navigator){navigator.serviceWorker.register('/sw.js',{scope:'/'}).then(reg=>{const notify=()=>{if(reg.waiting&&navigator.serviceWorker.controller){window.__ycSwWaiting=reg.waiting;window.dispatchEvent(new Event('yc-sw-update'));}};notify();reg.addEventListener('updatefound',()=>{const nw=reg.installing;if(nw)nw.addEventListener('statechange',()=>{if(nw.state==='installed')notify();});});}).catch(()=>{});}"
                </script>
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
    let vault = vault_store::VaultContext::new();
    let local_ready = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    if let Some(owner) = api::offline_owner() {
        auth.user_id.set(Some(owner));
        auth.auth_checked.set(true);
    }
    #[cfg(feature = "hydrate")]
    vault.listen();
    Effect::new(move |previous: Option<Option<Uuid>>| {
        let current = auth.user_id.get();
        if previous.flatten().is_some() && previous.flatten() != current {
            #[cfg(feature = "hydrate")]
            pages::draft::clear();
            pages::focus::clear_timer();
        }
        if vault.active_user.get_untracked() != current {
            vault.reset_for_account(current);
        }
        current
    });
    let env_ctx = environment::EnvironmentContext::new();
    provide_context(auth);
    provide_context(vault);
    provide_context(env_ctx);

    // Keep circadian environment smoothly synchronized (recomputes every 30s without refresh).
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        let pref = auth.scene_preference.get();
        let mode = auth.theme_mode.get();
        env_ctx.scene_preference.set(pref.clone());
        env_ctx.recompute(&pref, &mode);
    });

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        environment::fetch_weather_if_needed(env_ctx, false);
        set_interval(
            move || {
                env_ctx.recompute(
                    &auth.scene_preference.get_untracked(),
                    &auth.theme_mode.get_untracked(),
                );
                environment::fetch_weather_if_needed(env_ctx, false);
            },
            std::time::Duration::from_secs(30),
        );
    });

    // Check active HttpOnly session on client load and hydrate persisted environment preferences.
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if api::offline_owner().is_some() {
            return;
        }
        api::spawn(async move {
            match api::get_json::<MeResponse>("/api/auth/me").await {
                Ok(me) => {
                    auth.user_id.set(Some(me.user_id));
                    if api::local_mode() {
                        auth.auth_checked.set(true);
                        return;
                    }
                    if let Some(prefs) = me.preferences {
                        auth.apply_prefs(prefs);
                    }
                    // Load environment & personal targets in parallel (zero extra waterfall latency).
                    api::spawn(async move {
                        let prior = env_ctx.prefs.get_untracked();
                        if let Ok(env_prefs) =
                            api::get_json::<yearcraft_shared::environment::EnvironmentPreferences>(
                                "/api/preferences/environment",
                            )
                            .await
                        {
                            if auth.user_id.get_untracked() != Some(me.user_id)
                                || prior != env_ctx.prefs.get_untracked()
                            {
                                return;
                            }
                            env_ctx.apply_preferences(env_prefs);
                            environment::fetch_weather_if_needed(env_ctx, false);
                        }
                    });
                    api::spawn(async move {
                        if let Ok(t) =
                            api::get_json::<PersonalTargets>("/api/preferences/targets").await
                        {
                            auth.targets.set(t);
                        }
                    });
                }
                Err(_) => {
                    auth.user_id.set(None);
                }
            }
            auth.auth_checked.set(true);
        });
    });

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if !api::local_mode() {
            return;
        }
        if !vault.unlocked.get() {
            local_ready.set(false);
            companion_store::clear();
            auth.display_name.set(String::new());
            auth.year_word.set(String::new());
            auth.hidden_modules.set(vec![]);
            auth.targets.set(PersonalTargets::default());
            auth.toast.set(None);
            env_ctx.apply_preferences(Default::default());
            return;
        }
        let stamp = vault_store::epoch();
        api::spawn(async move {
            if let Err(error) = companion_store::load(auth, vault, stamp).await {
                if vault.current(stamp) {
                    auth.show_toast(error);
                }
            }
            if !vault.current(stamp) {
                return;
            }
            local_ready.set(true);
            if let Err(e) =
                api::send_json::<_, serde_json::Value>("PUT", "/api/local/checkpoint", &()).await
            {
                if vault.current(stamp) {
                    auth.show_toast(e);
                }
            }
            if let Ok(Some(p)) = api::get_json::<Option<UserPreferences>>("/api/preferences").await
            {
                if !vault.current(stamp) {
                    return;
                }
                auth.apply_prefs(p);
            }
            if let Ok(p) = api::get_json("/api/preferences/environment").await {
                if !vault.current(stamp) {
                    return;
                }
                env_ctx.apply_preferences(p);
            }
            if let Ok(t) = api::get_json("/api/preferences/targets").await {
                if vault.current(stamp) {
                    auth.targets.set(t);
                }
            }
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
        <Router>
            <PageTitle/>
            <AtmosphericBackdrop/>
            <div class=move || if auth.user_id.get().is_some() { "yc-shell" } else { "yc-public-shell" }>
                <Show
                    when=move || auth.user_id.get().is_some()
                    fallback=move || view! {
                        <Show when=move || auth.auth_checked.get()>
                            <PublicHeader/>
                        </Show>
                    }
                >
                    <Sidebar/>
                </Show>
                <main class=move || if auth.user_id.get().is_some() { "yc-workspace" } else { "yc-public-main" }>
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
                        <Show when=move || !api::local_mode() || auth.user_id.get().is_none() || (vault.unlocked.get() && local_ready.get() && vault.recovery.get().is_none())
                            fallback=move ||view!{<Card><h1>"Unlock this device"</h1><vault_panel::LocalVaultPanel/></Card>}>
                        <Routes fallback=|| view! { <Card><h2>"Page not found"</h2><p class="yc-muted">"Use the standard .rs page URLs from the navigation."</p></Card> }>
                            // Single canonical .rs standard routes (no duplicates or legacy aliases)
                            <Route path=StaticSegment("") view=HomePage/>
                            <Route path=StaticSegment("Home.rs") view=HomePage/>
                            <Route path=StaticSegment("Sign-In.rs") view=SignInPage/>
                            <Route path=StaticSegment("Sign-Up.rs") view=SignUpPage/>

                            // Private routes (guarded by session — signed-out users see AuthGate)
                            <Route path=StaticSegment("Today.rs") view=move || if auth.user_id.get().is_some() { view! { <TodayPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Focus.rs") view=move || if auth.user_id.get().is_some() { view! { <FocusPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Insights.rs") view=move || if auth.user_id.get().is_some() { view! { <pages::home::Insights full=true/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Calendar.rs") view=move || if auth.user_id.get().is_some() { view! { <CalendarPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Health.rs") view=move || if auth.user_id.get().is_some() { view! { <HealthPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Goals.rs") view=move || if auth.user_id.get().is_some() { view! { <GoalsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Goals"), ParamSegment("id")) view=move || if auth.user_id.get().is_some() { view! { <GoalDetailPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Finances.rs") view=move || if auth.user_id.get().is_some() { view! { <FinancesPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Library.rs") view=move || if auth.user_id.get().is_some() { view! { <pages::library::LibraryPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Content.rs") view=move || if auth.user_id.get().is_some() { view! { <ContentPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Vision-Board.rs") view=move || if auth.user_id.get().is_some() { view! { <VisionBoardPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Year-In-Dots.rs") view=move || if auth.user_id.get().is_some() { view! { <YearInDotsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Monthly-Reset.rs") view=move || if auth.user_id.get().is_some() { view! { <MonthlyResetPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=StaticSegment("Settings.rs") view=move || if auth.user_id.get().is_some() { view! { <SettingsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Settings"), ParamSegment("section"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <SettingsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>

                            // Canonical dated per-user .rs routes: /{PageName}/{username}/{YYYY}/{Month}/{DD}.rs
                            <Route path=(StaticSegment("Home"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=HomePage/>
                            <Route path=(StaticSegment("Today"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <TodayPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Focus"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <FocusPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Insights"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <pages::home::Insights full=true/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Calendar"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <CalendarPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Health"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <HealthPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Goals"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <GoalsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Finances"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <FinancesPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Library"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <pages::library::LibraryPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Content"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <ContentPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Vision-Board"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <VisionBoardPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Year-In-Dots"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <YearInDotsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Monthly-Reset"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <MonthlyResetPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                            <Route path=(StaticSegment("Settings"), ParamSegment("username"), ParamSegment("year"), ParamSegment("month"), ParamSegment("day")) view=move || if auth.user_id.get().is_some() { view! { <SettingsPage/> }.into_any() } else { view! { <AuthGate/> }.into_any() }/>
                        </Routes>
                        </Show>
                    </div>
                </main>
                <Show when=move || auth.auth_checked.get() && auth.user_id.get().is_none()>
                    <footer class="yc-public-footer">
                        <div class="yc-public-nav-inner">
                            <span class="yc-subtle">"YearCraft · 2027 Personal Life Planner"</span>
                            <div class="yc-row">
                                <a href="/Sign-In.rs" class="yc-subtle" style="text-decoration:none">"Sign in"</a>
                                <a href="/Sign-Up.rs" class="yc-subtle" style="text-decoration:none">"Create account"</a>
                            </div>
                        </div>
                    </footer>
                </Show>
            </div>
            <AuthModal/>
            <Show when=move || !api::local_mode() || (local_ready.get() && vault.unlocked.get())><WellnessCompanion/></Show>
            <PwaBanner/>
        </Router>
    }
}

#[component]
fn PageTitle() -> impl IntoView {
    let location = leptos_router::hooks::use_location();
    let title = move || {
        let path = location.pathname.get();
        let mut parts = path
            .trim_start_matches('/')
            .split('/')
            .filter(|s| !s.is_empty());
        let first = parts.next().unwrap_or("").to_ascii_lowercase();
        let second = parts.next();
        let name = match first.as_str() {
            "" | "home" => "Home",
            "today" => "Today",
            "focus" => "Focus",
            "calendar" => "Calendar",
            "health" => "Health",
            "goals" => match second {
                Some(s) if s.len() > 20 => "Goal Details",
                _ => "Goals",
            },
            "finances" => "Finances",
            "library" => "Library",
            "content" => "Content",
            "vision-board" => "Vision Board",
            "year-in-dots" => "Year in Dots",
            "monthly-reset" => "Monthly Reset",
            "settings" => "Settings",
            "sign-in" | "signin" => "Sign In",
            "sign-up" | "signup" => "Sign Up",
            _ => "Page Not Found",
        };
        format!("Year Craft | {name}")
    };
    view! { <Title text=title/> }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn open_offline() {
    if api::local_mode() && api::offline_owner().is_some() {
        leptos::mount::mount_to_body(App);
    }
}
