//! Dedicated editorial Home page (`/`, `/Home`) — the front door to YearCraft.

use super::{time_greeting, today_naive, MountainJourney};
use crate::{components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::GoalItem;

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

    // Real goal progress when signed in (starts clean at 0 for guests).
    let (goal_pct, set_goal_pct) = signal(0u8);
    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            crate::api::spawn(async move {
                if let Ok(list) = crate::api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    let vals: Vec<i16> = list.iter().map(|g| g.progress).collect();
                    set_goal_pct.set(yearcraft_shared::calc::overall_goal_progress(&vals));
                }
            });
        } else {
            set_goal_pct.set(0);
        }
    });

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

    let modules = [
        (
            "Today",
            "Tasks, habits, mood, water & daily journal.",
            "/Today",
        ),
        (
            "Calendar",
            "Month overview and focused daily agenda.",
            "/Calendar",
        ),
        (
            "Health",
            "Activity rings, sleep, workouts & meals.",
            "/Health",
        ),
        (
            "Goals",
            "Mountain ascent journey & progress tracking.",
            "/Goals",
        ),
        (
            "Finances",
            "Multi-currency ledger & illustrated savings jar.",
            "/Finances",
        ),
        (
            "Content",
            "4-stage Kanban board for ideas to published.",
            "/Content",
        ),
        (
            "Vision Board",
            "Masonry canvas of affirmations & imagery.",
            "/Vision-Board",
        ),
        (
            "Year in Dots",
            "365-day mood poster with aligned dates.",
            "/Year-In-Dots",
        ),
        (
            "Monthly Reset",
            "Guided reflection journal for every month.",
            "/Monthly-Reset",
        ),
        (
            "Settings",
            "Themes, accent swatches & account security.",
            "/Settings",
        ),
    ];

    view! {
        <section class="yc-home-hero">
            <div class="yc-home-hero-top">
                <div class="yc-home-eyebrow-row">
                    <span class="yc-eyebrow">{date_label}</span>
                    <span class="yc-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                </div>
                <h1 class="yc-home-title">
                    {move || {
                        let name = auth.display_name.get();
                        if auth.user_id.get().is_some() && !name.trim().is_empty() {
                            format!("{}, {}.", time_greeting(), name.trim())
                        } else {
                            "Design your 2027, one quiet day at a time.".to_string()
                        }
                    }}
                </h1>
                <p class="yc-home-sub">
                    "A calm, personal life planner bringing together your daily focus, habits, health, goals, finances, and monthly reflections in one private space."
                </p>
                <div class="yc-row yc-mt-3">
                    <Show
                        when=move || auth.user_id.get().is_some()
                        fallback=move || view! {
                            <a href="/Sign-Up" class="yc-btn yc-btn-primary">"Create free account"</a>
                            <a href="/Sign-In" class="yc-btn">"Sign in"</a>
                        }
                    >
                        <a href=move || route_for("/Today") class="yc-btn yc-btn-primary">"Open Today →"</a>
                        <a href=move || route_for("/Goals") class="yc-btn">"Review Goals"</a>
                        <a href=move || route_for("/Year-In-Dots") class="yc-btn yc-btn-ghost">"Year in Dots"</a>
                    </Show>
                </div>
            </div>
            <div class="yc-home-visual">
                <MountainJourney progress=Signal::derive(move || goal_pct.get())/>
                <div class="yc-home-visual-meta">
                    <span class="yc-eyebrow">"2027 Ascent"</span>
                    <span class="yc-subtle yc-num">
                        {move || if auth.user_id.get().is_some() {
                            format!("{}% overall goal progress", goal_pct.get())
                        } else {
                            "Sign in to track your real progress".to_string()
                        }}
                    </span>
                </div>
            </div>
        </section>

        <section class="yc-home-highlights">
            <div class="yc-highlight-card">
                <span class="yc-eyebrow">"Daily Rhythm"</span>
                <h2 class="yc-mt-1">"Focus & Habits"</h2>
                <p class="yc-muted yc-mt-1">"Capture intentions, tick daily habits with 7-day dots, log mood & water, and journal freely."</p>
            </div>
            <div class="yc-highlight-card">
                <span class="yc-eyebrow">"Exact Decimal"</span>
                <h2 class="yc-mt-1">"Multi-Currency Finances"</h2>
                <p class="yc-muted yc-mt-1">"Track income, expenses, and balance in INR, USD, EUR, GBP, JPY, and more with a live savings jar."</p>
            </div>
            <div class="yc-highlight-card">
                <span class="yc-eyebrow">"Annual Poster"</span>
                <h2 class="yc-mt-1">"Year in Dots"</h2>
                <p class="yc-muted yc-mt-1">"Watch every day of 2027 take color month by month with aligned 1–31 date columns."</p>
            </div>
        </section>

        <Card>
            <div class="yc-card-head">
                <div>
                    <h2>{move || if auth.user_id.get().is_some() { "Your Workspace" } else { "What's Inside YearCraft" }}</h2>
                    <p class="yc-subtle">
                        {move || if auth.user_id.get().is_some() {
                            "Jump straight into any module."
                        } else {
                            "Ten focused modules unlocked when you sign in."
                        }}
                    </p>
                </div>
            </div>
            <div class="yc-home-grid">
                {modules.into_iter().map(|(name, desc, href)| {
                    view! {
                        <Show
                            when=move || auth.user_id.get().is_some()
                            fallback=move || view! {
                                <div class="yc-home-tile">
                                    <div class="yc-row-between">
                                        <h3>{name}</h3>
                                        <span class="yc-subtle">"Private"</span>
                                    </div>
                                    <p class="yc-subtle yc-mt-1">{desc}</p>
                                </div>
                            }
                        >
                            <a href=move || route_for(href) class="yc-home-tile">
                                <div class="yc-row-between">
                                    <h3>{name}</h3>
                                    <span class="yc-subtle">"→"</span>
                                </div>
                                <p class="yc-subtle yc-mt-1">{desc}</p>
                            </a>
                        </Show>
                    }
                }).collect_view()}
            </div>
        </Card>

        <section class="yc-home-about">
            <Card>
                <span class="yc-eyebrow">"About YearCraft"</span>
                <h2 class="yc-mt-1">"One calm system for your entire year"</h2>
                <p class="yc-muted yc-mt-2" style="line-height:1.7">
                    "YearCraft brings daily planning, habit streaks, health tracking, long-term goals, multi-currency personal finances, content planning, vision boarding, annual mood reflection, and monthly resets into a single distraction-free workspace. Nothing is cluttered, nothing is fabricated—every page starts clean and grows with your real life."
                </p>
                <div class="yc-home-steps yc-mt-3">
                    <div class="yc-home-step">
                        <span class="yc-prompt-num">"01"</span>
                        <h3 class="yc-mt-1">"Create your private space"</h3>
                        <p class="yc-subtle yc-mt-1">"Sign up with email or Gmail. Your data is strictly isolated under your own account."</p>
                    </div>
                    <div class="yc-home-step">
                        <span class="yc-prompt-num">"02"</span>
                        <h3 class="yc-mt-1">"Plan daily, reflect monthly"</h3>
                        <p class="yc-subtle yc-mt-1">"Use Today, Calendar, and Health every day; pause with Monthly Reset and Year in Dots to see the bigger picture."</p>
                    </div>
                    <div class="yc-home-step">
                        <span class="yc-prompt-num">"03"</span>
                        <h3 class="yc-mt-1">"Track progress honestly"</h3>
                        <p class="yc-subtle yc-mt-1">"Watch goals climb the mountain, savings fill the jar in your currency, and habits build real streaks."</p>
                    </div>
                </div>
            </Card>
        </section>

        <section class="yc-home-highlights">
            <Card class="yc-card-tight">
                <span class="yc-eyebrow">"Privacy First"</span>
                <h3 class="yc-mt-1">"Encrypted & User-Isolated"</h3>
                <p class="yc-subtle yc-mt-1">"Argon2id password hashing, HttpOnly session cookies, CSRF protection, and strict per-user database isolation."</p>
            </Card>
            <Card class="yc-card-tight">
                <span class="yc-eyebrow">"Exact Precision"</span>
                <h3 class="yc-mt-1">"Zero Rounding Errors"</h3>
                <p class="yc-subtle yc-mt-1">"Financial calculations use exact decimal arithmetic across INR, USD, EUR, GBP, JPY, CAD, AUD, SGD, AED, and CHF."</p>
            </Card>
            <Card class="yc-card-tight">
                <span class="yc-eyebrow">"Persistent Sync"</span>
                <h3 class="yc-mt-1">"Always Saved in the Cloud"</h3>
                <p class="yc-subtle yc-mt-1">"Every task, habit, journal entry, workout, goal, and transaction persists securely in Neon PostgreSQL."</p>
            </Card>
        </section>
    }
}
