//! Dedicated editorial Home page (`/`, `/Home`) with peaceful floating 3D ambient backdrop.

use super::{time_greeting, today_naive};
use crate::AuthState;
use leptos::prelude::*;

/// Calm, GPU-composited 3D floating geometric sculptures (pure CSS 3D transforms).
/// Respects `prefers-reduced-motion` and `[data-reduced-motion="true"]`.
#[component]
fn AmbientScene3D() -> impl IntoView {
    view! {
        <div class="yc-scene-3d" aria-hidden="true">
            // Floating 3D ring sculpture (top-right)
            <div class="yc-obj-3d yc-ring-3d-a"></div>
            // Second slow tilted ring (lower-left)
            <div class="yc-obj-3d yc-ring-3d-b"></div>
            // Sculpted 3D translucent paper cube (right-mid)
            <div class="yc-cube-wrap yc-cube-a">
                <div class="yc-cube-3d">
                    <span class="yc-face f-front"></span>
                    <span class="yc-face f-back"></span>
                    <span class="yc-face f-right"></span>
                    <span class="yc-face f-left"></span>
                    <span class="yc-face f-top"></span>
                    <span class="yc-face f-bottom"></span>
                </div>
            </div>
            // Smaller quiet 3D prism cube (top-left)
            <div class="yc-cube-wrap yc-cube-b">
                <div class="yc-cube-3d yc-cube-sm">
                    <span class="yc-face f-front"></span>
                    <span class="yc-face f-back"></span>
                    <span class="yc-face f-right"></span>
                    <span class="yc-face f-left"></span>
                    <span class="yc-face f-top"></span>
                    <span class="yc-face f-bottom"></span>
                </div>
            </div>
            // Soft warm ambient sphere (depth anchor)
            <div class="yc-orb-3d yc-orb-a"></div>
            <div class="yc-orb-3d yc-orb-b"></div>
        </div>
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let date_label = today.format("%A, %d %B %Y").to_string();

    // Live digital clock with seconds.
    #[allow(unused_variables)]
    let (clock_time, set_clock_time) =
        signal(chrono::Local::now().format("%I:%M:%S %p").to_string());
    #[cfg(feature = "hydrate")]
    {
        let format_js_now = || {
            let d = js_sys::Date::new_0();
            let h24 = d.get_hours();
            let m = d.get_minutes();
            let s = d.get_seconds();
            let ampm = if h24 >= 12 { "PM" } else { "AM" };
            let h12 = match h24 % 12 {
                0 => 12,
                x => x,
            };
            format!("{h12:02}:{m:02}:{s:02} {ampm}")
        };
        Effect::new(move |_| {
            set_clock_time.set(format_js_now());
            set_interval(
                move || {
                    set_clock_time.set(format_js_now());
                },
                std::time::Duration::from_secs(1),
            );
        });
    }

    let route_for = move |base: &'static str| {
        if auth.user_id.get().is_some() {
            format!(
                "{base}/{}/{}",
                auth.username_slug(),
                AuthState::date_path_suffix()
            )
        } else {
            base.to_string()
        }
    };

    let chapters = [
        (
            "01",
            "Daily Rhythm",
            "Today · Calendar · Health",
            "Start mornings with focus tasks, quiet habits, mood check-ins, hydration, sleep, and a few honest lines of journaling.",
            "/Today",
        ),
        (
            "02",
            "Long Horizon",
            "Goals · Year in Dots · Monthly Reset",
            "Watch your year unfold day by day with aligned annual dots, steady goal milestones, and unhurried monthly reflections.",
            "/Goals",
        ),
        (
            "03",
            "Life & Craft",
            "Finances · Content · Vision Board",
            "Track income and savings with exact precision in your currency, shape ideas through publication, and collect what inspires you.",
            "/Finances",
        ),
    ];

    view! {
        <AmbientScene3D/>

        <div class="yc-editorial-home">
            <section class="yc-ed-hero">
                <div class="yc-ed-meta">
                    <span>{date_label}</span>
                    <span class="yc-ed-sep">"·"</span>
                    <span class="yc-ed-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                </div>
                <h1 class="yc-ed-title">
                    {move || {
                        let name = auth.display_name.get();
                        if auth.user_id.get().is_some() && !name.trim().is_empty() {
                            format!("{}, {}.", time_greeting(), name.trim())
                        } else {
                            "A quieter way to shape your year.".to_string()
                        }
                    }}
                </h1>
                <p class="yc-ed-lead">
                    "YearCraft is a private, unhurried planner for 2027 — bringing daily focus, habits, health, goals, finances, and reflection into one calm place."
                </p>
                <div class="yc-ed-actions">
                    <Show
                        when=move || auth.user_id.get().is_some()
                        fallback=move || view! {
                            <a href="/Sign-Up" class="yc-btn yc-btn-primary yc-btn-lg">"Start your 2027"</a>
                            <a href="/Sign-In" class="yc-btn yc-btn-lg yc-btn-ghost">"Sign in →"</a>
                        }
                    >
                        <a href=move || route_for("/Today") class="yc-btn yc-btn-primary yc-btn-lg">"Open Today →"</a>
                        <a href=move || route_for("/Year-In-Dots") class="yc-btn yc-btn-lg yc-btn-ghost">"Year in Dots"</a>
                    </Show>
                </div>
            </section>

            <section class="yc-ed-index" aria-label="What is inside YearCraft">
                <div class="yc-ed-index-label">"Inside the planner"</div>
                {chapters.into_iter().map(|(num, title, modules, desc, href)| {
                    view! {
                        <div class="yc-ed-row">
                            <span class="yc-ed-num yc-num">{num}</span>
                            <div class="yc-ed-row-body">
                                <div class="yc-ed-row-head">
                                    <h2 class="yc-ed-row-title">{title}</h2>
                                    <span class="yc-ed-mods">{modules}</span>
                                </div>
                                <p class="yc-ed-row-desc">{desc}</p>
                            </div>
                            <Show
                                when=move || auth.user_id.get().is_some()
                                fallback=|| view! { <span class="yc-ed-lock">"Private"</span> }
                            >
                                <a href=move || route_for(href) class="yc-ed-row-link">"Open →"</a>
                            </Show>
                        </div>
                    }
                }).collect_view()}
            </section>

            <section class="yc-ed-closing">
                <blockquote class="yc-ed-quote">
                    "“Designed to stay out of your way — private by default, exact with every number, and completely yours.”"
                </blockquote>
                <div class="yc-ed-notes">
                    <span>"Argon2id & HttpOnly sessions"</span>
                    <span>"·"</span>
                    <span>"Exact decimal multi-currency"</span>
                    <span>"·"</span>
                    <span>"Cloud-synced with PostgreSQL"</span>
                </div>
            </section>
        </div>
    }
}
