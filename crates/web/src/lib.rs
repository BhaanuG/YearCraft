//! Leptos frontend application (SSR + WASM hydration) for YearCraft.

pub mod components;

use components::{GlassCard, Sidebar};
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    StaticSegment,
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
        <Title text="YearCraft — 2027 Life Planner"/>
        <Router>
            <div class="yc-layout">
                <Sidebar/>
                <main class="yc-main">
                    <Routes fallback=|| view! { <GlassCard><h2>"Page not found"</h2></GlassCard> }>
                        <Route path=StaticSegment("") view=TodayPage/>
                        <Route path=StaticSegment("calendar") view=|| view! { <ModuleStub title="Calendar" subtitle="Monthly & annual planning"/> }/>
                        <Route path=StaticSegment("health") view=|| view! { <ModuleStub title="Health" subtitle="Water, sleep, steps & workouts"/> }/>
                        <Route path=StaticSegment("goals") view=|| view! { <ModuleStub title="Goals" subtitle="Milestones & mountain progression"/> }/>
                        <Route path=StaticSegment("finances") view=|| view! { <ModuleStub title="Finances" subtitle="Budgets, transactions & savings jar"/> }/>
                        <Route path=StaticSegment("content") view=|| view! { <ModuleStub title="Content" subtitle="Ideas, drafts & publishing calendar"/> }/>
                        <Route path=StaticSegment("vision-board") view=|| view! { <ModuleStub title="Vision Board" subtitle="Visual inspiration & goal links"/> }/>
                        <Route path=StaticSegment("year-in-dots") view=|| view! { <ModuleStub title="Year in Dots" subtitle="365 days of mood"/> }/>
                        <Route path=StaticSegment("monthly-reset") view=|| view! { <ModuleStub title="Monthly Reset" subtitle="Guided reflection & archive"/> }/>
                        <Route path=StaticSegment("settings") view=|| view! { <ModuleStub title="Settings" subtitle="Profile, themes & data export"/> }/>
                    </Routes>
                </main>
            </div>
        </Router>
    }
}

#[component]
fn TodayPage() -> impl IntoView {
    view! {
        <GlassCard>
            <h1>"Good morning"</h1>
            <p>"Your 2027 daily workspace is ready."</p>
        </GlassCard>
    }
}

#[component]
fn ModuleStub(title: &'static str, subtitle: &'static str) -> impl IntoView {
    view! {
        <GlassCard>
            <h1>{title}</h1>
            <p>{subtitle}</p>
        </GlassCard>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
