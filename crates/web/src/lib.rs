//! Leptos frontend application (SSR + WASM hydration) for YearCraft.

pub mod components;
pub mod pages;

use components::{GlassCard, Sidebar};
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    StaticSegment,
};
use pages::{
    CalendarPage, ContentPage, FinancesPage, GoalsPage, HealthPage, MonthlyResetPage, SettingsPage,
    TodayPage, VisionBoardPage, YearInDotsPage,
};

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

    view! {
        <Stylesheet id="leptos" href="/pkg/yearcraft-web.css"/>
        <Title text="Year Craft — 2027 Life Planner"/>
        <Router>
            <div class="yc-layout">
                <Sidebar/>
                <main class="yc-main">
                    <Routes fallback=|| view! { <GlassCard><h2>"Page not found"</h2></GlassCard> }>
                        <Route path=StaticSegment("") view=TodayPage/>
                        <Route path=StaticSegment("calendar") view=CalendarPage/>
                        <Route path=StaticSegment("health") view=HealthPage/>
                        <Route path=StaticSegment("goals") view=GoalsPage/>
                        <Route path=StaticSegment("finances") view=FinancesPage/>
                        <Route path=StaticSegment("content") view=ContentPage/>
                        <Route path=StaticSegment("vision-board") view=VisionBoardPage/>
                        <Route path=StaticSegment("year-in-dots") view=YearInDotsPage/>
                        <Route path=StaticSegment("monthly-reset") view=MonthlyResetPage/>
                        <Route path=StaticSegment("settings") view=SettingsPage/>
                    </Routes>
                </main>
            </div>
        </Router>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
