//! Home route (`/`, `/Home`):
//! - Signed OUT: calm, human editorial landing page with peaceful floating 3D background (no infra jargon).
//! - Signed IN: real data-backed Personal Dashboard aggregating Neon PostgreSQL via `/api/dashboard`.

use super::{today_naive, MountainJourney};
use crate::{api, components::Card, environment::EnvironmentContext, AuthState};
use leptos::prelude::*;
use yearcraft_shared::{
    format_money,
    intelligence::{Recommendation, RecommendationAction},
    DashboardSnapshot,
};

/// Calm, GPU-composited 3D floating geometric sculptures (pure CSS 3D transforms).
#[component]
fn AmbientScene3D() -> impl IntoView {
    view! {
        <div class="yc-scene-3d" aria-hidden="true">
            <div class="yc-obj-3d yc-ring-3d-a"></div>
            <div class="yc-obj-3d yc-ring-3d-b"></div>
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
            <div class="yc-orb-3d yc-orb-a"></div>
            <div class="yc-orb-3d yc-orb-b"></div>
        </div>
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let env_ctx = expect_context::<EnvironmentContext>();
    let today = today_naive();
    let date_label = today.format("%A, %d %B %Y").to_string();
    let date_label_dash = date_label.clone();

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

    let (snapshot, set_snapshot) = signal(Option::<DashboardSnapshot>::None);
    let (recommendations, set_recommendations) = signal(Vec::<Recommendation>::new());
    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(snap) =
                    api::get_json::<DashboardSnapshot>(&format!("/api/dashboard?date={today}"))
                        .await
                {
                    set_snapshot.set(Some(snap));
                }
                if let Ok(recs) =
                    api::get_json::<Vec<Recommendation>>("/api/intelligence/recommendations").await
                {
                    set_recommendations.set(recs);
                }
            });
        } else {
            set_snapshot.set(None);
            set_recommendations.set(Vec::new());
        }
    });

    let send_rec_feedback = move |key: String, status: &'static str, title: Option<String>| {
        #[derive(serde::Serialize)]
        struct FeedbackBody {
            rec_key: String,
            title: Option<String>,
            status: &'static str,
        }
        let owner = auth.user_id.get_untracked();
        api::spawn(async move {
            let result = api::send_json::<_, serde_json::Value>(
                "PUT",
                "/api/intelligence/feedback",
                &FeedbackBody {
                    rec_key: key.clone(),
                    status,
                    title,
                },
            )
            .await;
            if auth.user_id.get_untracked() != owner {
                return;
            }
            if result.is_ok() {
                set_recommendations.update(|l| l.retain(|r| r.key != key));
                if status == "accepted" {
                    auth.show_toast("Task added to Today.")
                }
            } else {
                auth.show_toast("Could not save this action. Refresh and try again.")
            }
        });
    };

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
        ),
        (
            "02",
            "Long Horizon",
            "Goals · Year in Dots · Monthly Reset",
            "Watch your year unfold day by day with aligned annual dots, steady goal milestones, and unhurried monthly reflections.",
        ),
        (
            "03",
            "Life & Craft",
            "Finances · Content · Vision Board",
            "Track income and savings clearly in your currency, shape ideas through publication, and collect what inspires you.",
        ),
    ];

    view! {
        <Show
            when=move || auth.user_id.get().is_some()
            fallback=move || view! {
                <AmbientScene3D/>
                <div class="yc-editorial-home">
                    <section class="yc-ed-hero">
                        <div class="yc-ed-meta">
                            <span>{date_label.clone()}</span>
                            <span class="yc-ed-sep">"·"</span>
                            <span class="yc-ed-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                        </div>
                        <h1 class="yc-ed-title">"A quieter way to shape your year."</h1>
                        <p class="yc-ed-lead">
                            "YearCraft is a calm personal planner for 2027 — bringing daily focus, habits, health, goals, finances, and reflection into one private space."
                        </p>
                        <div class="yc-ed-actions">
                            <a href="/Sign-Up" class="yc-btn yc-btn-primary yc-btn-lg">"Start your 2027"</a>
                            <a href="/Sign-In" class="yc-btn yc-btn-lg yc-btn-ghost">"Sign in →"</a>
                        </div>
                    </section>

                    <section class="yc-ed-index" aria-label="What is inside YearCraft">
                        <div class="yc-ed-index-label">"Inside the planner"</div>
                        {chapters.into_iter().map(|(num, title, modules, desc)| view! {
                            <div class="yc-ed-row">
                                <span class="yc-ed-num yc-num">{num}</span>
                                <div class="yc-ed-row-body">
                                    <div class="yc-ed-row-head">
                                        <h2 class="yc-ed-row-title">{title}</h2>
                                        <span class="yc-ed-mods">{modules}</span>
                                    </div>
                                    <p class="yc-ed-row-desc">{desc}</p>
                                </div>
                                <span class="yc-ed-lock">"Private"</span>
                            </div>
                        }).collect_view()}
                    </section>

                    <section class="yc-ed-closing">
                        <blockquote class="yc-ed-quote">
                            "“Designed to stay out of your way — calm by default, honest with every number, and completely yours.”"
                        </blockquote>
                    </section>
                </div>
            }
        >
            <header class="yc-page-head">
                <div>
                    <div class="yc-eyebrow">{date_label_dash.clone()}</div>
                    <h1>{move || {
                        let greet = env_ctx.state.get().phase.greeting();
                        let name = auth.display_name.get();
                        if name.trim().is_empty() {
                            format!("{greet}.")
                        } else {
                            format!("{greet}, {}.", name.trim())
                        }
                    }}</h1>
                </div>
                <div class="yc-row">
                    <span class="yc-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                    <a href=move || route_for("/Today") class="yc-btn yc-btn-primary yc-btn-sm">"Open Today"</a>
                </div>
            </header>

            {move || match snapshot.get() {
                None => view! {
                    <div class="yc-empty">"Loading your workspace overview..."</div>
                }.into_any(),
                Some(snap) => {
                    let cur = snap.currency.clone();
                    let goal_sig = Signal::derive(move || snap.overall_goal_progress);
                    view! {
                        <div class="yc-kpi-grid">
                            <a href=move || route_for("/Today") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">"Tasks"</div>
                                <div class="yc-kpi-value">{snap.open_tasks}</div>
                                <div class="yc-subtle yc-num">{format!("{} completed today", snap.completed_tasks_today)}</div>
                            </a>
                            <a href=move || route_for("/Today") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">"Habits"</div>
                                <div class="yc-kpi-value">{format!("{}/{}", snap.habits_done_today, snap.active_habits)}</div>
                                <div class="yc-subtle">"checked off today"</div>
                            </a>
                            <a href=move || route_for("/Finances") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">{format!("Balance ({})", cur)}</div>
                                <div class="yc-kpi-value">{format_money(snap.finance_summary.net_balance, &cur)}</div>
                                <div class="yc-subtle yc-num">{format!("{} in · {} out", format_money(snap.finance_summary.total_income, &cur), format_money(snap.finance_summary.total_expenses, &cur))}</div>
                            </a>
                        </div>

                        <div class="yc-today-grid">
                            <div class="yc-stack" style="gap:18px">
                                <Card>
                                    <div class="yc-card-head">
                                        <h2>{format!("{} Goal Ascent", snap.planning_year)}</h2>
                                        <span class="yc-badge yc-badge-accent yc-num">{format!("{}%", snap.overall_goal_progress)}</span>
                                    </div>
                                    <MountainJourney progress=goal_sig compact=true/>
                                    <div class="yc-row-between yc-mt-2">
                                        <span class="yc-subtle yc-num">{format!("{} active goals", snap.active_goals)}</span>
                                        <a href=move || route_for("/Goals") class="yc-ed-row-link">"Manage goals →"</a>
                                    </div>
                                </Card>

                                <Card>
                                    <div class="yc-card-head">
                                        <h2>"Upcoming Schedule"</h2>
                                        <a href=move || route_for("/Calendar") class="yc-ed-row-link">"Calendar →"</a>
                                    </div>
                                    {if snap.upcoming_events.is_empty() {
                                        view! { <p class="yc-subtle">"No upcoming events scheduled."</p> }.into_any()
                                    } else {
                                        view! {
                                            <ul class="yc-list">
                                                {snap.upcoming_events.into_iter().map(|ev| view! {
                                                    <li class="yc-task-row">
                                                        <span>{ev.title}</span>
                                                        <span class="yc-badge yc-num">{ev.event_date.format("%d %b").to_string()}</span>
                                                    </li>
                                                }).collect_view()}
                                            </ul>
                                        }.into_any()
                                    }}
                                </Card>
                            </div>

                            <div class="yc-stack" style="gap:18px">
                                <Card class="yc-card-tight">
                                    <div class="yc-row-between">
                                        <h3>"Wellness Today"</h3>
                                        <a href=move || route_for("/Health") class="yc-ed-row-link">"Open →"</a>
                                    </div>
                                    <div class="yc-stack yc-mt-2" style="gap:8px">
                                        <div class="yc-row-between"><span class="yc-muted">"Water"</span><span class="yc-num" style="font-weight:600">{format!("{}/8 glasses", snap.water_today)}</span></div>
                                        <div class="yc-row-between"><span class="yc-muted">"Steps"</span><span class="yc-num" style="font-weight:600">{snap.steps_today}</span></div>
                                        <div class="yc-row-between"><span class="yc-muted">"Sleep"</span><span class="yc-num" style="font-weight:600">{snap.sleep_hours_today.map(|h| format!("{h}h")).unwrap_or_else(|| "—".into())}</span></div>
                                    </div>
                                </Card>

                                <Card class="yc-card-tight">
                                    <h3>"Today's Journal"</h3>
                                    <p class="yc-muted yc-mt-1" style="line-height:1.6">
                                        {snap.latest_journal_excerpt.unwrap_or_else(|| "No journal entry yet today. Capture a quick reflection when you're ready.".into())}
                                    </p>
                                    <div class="yc-mt-2">
                                        <a href=move || route_for("/Today") class="yc-ed-row-link">"Write in Today →"</a>
                                    </div>
                                </Card>
                            </div>
                        </div>

                        <Show when=move || !recommendations.get().is_empty()>
                            <Card>
                                <div class="yc-card-head">
                                    <div>
                                        <div class="yc-eyebrow">"Personal Intelligence"</div>
                                        <h2>"Insights & Next Steps"</h2>
                                    </div>
                                    <span class="yc-subtle yc-num">{move || format!("{} active", recommendations.get().len())}</span>
                                </div>
                                <div class="yc-stack" style="gap:12px">
                                    <For each=move || recommendations.get() key=|r| r.key.clone() let:rec>
                                        <div class="yc-home-step">
                                            <div class="yc-row-between">
                                                <div class="yc-row">
                                                    <span class="yc-badge yc-badge-accent">{rec.category.label()}</span>
                                                    <span class="yc-badge">{rec.urgency.label()}</span>
                                                </div>
                                                <button
                                                    type="button"
                                                    class="yc-btn yc-btn-sm yc-btn-ghost"
                                                    on:click={
                                                        let key = rec.key.clone();
                                                        move |_| send_rec_feedback(key.clone(), "dismissed",None)
                                                    }
                                                >"Dismiss"</button>
                                                <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click={
                                                    let key=rec.key.clone();
                                                    move |_|send_rec_feedback(key.clone(),"snoozed",None)
                                                }>"Snooze 24h"</button>
                                            </div>
                                            <h3 class="yc-mt-1">{rec.title.clone()}</h3>
                                            <p class="yc-muted yc-mt-1">{rec.observation.clone()}</p>
                                            <p class="yc-subtle yc-mt-1">{format!("{} · {}", rec.supporting_data, rec.assumptions)}</p>
                                            <div class="yc-row yc-mt-2">
                                                {match rec.action.clone() {
                                                    RecommendationAction::CreateTask { title, due_date } => {
                                                        let key = rec.key.clone();
                                                        let (draft,set_draft)=signal(title);
                                                        view! {
                                                            <details>
                                                                <summary>{rec.suggested_action_label.clone()}</summary>
                                                                <label>"Task title"
                                                                    <input maxlength="280" prop:value=move ||draft.get() on:input=move |ev|set_draft.set(event_target_value(&ev))/>
                                                                </label>
                                                                <p>{due_date.map(|d|format!("Due {d}"))}</p>
                                                                <button type="button" class="yc-btn yc-btn-sm yc-btn-primary"
                                                                    disabled=move ||draft.get().trim().is_empty()
                                                                    on:click=move |_|send_rec_feedback(key.clone(),"accepted",Some(draft.get_untracked()))>
                                                                    "Confirm task"
                                                                </button>
                                                            </details>
                                                        }.into_any()
                                                    }
                                                    RecommendationAction::OpenModule { href, label } => view! {
                                                        <a href=href class="yc-btn yc-btn-sm">{label}</a>
                                                    }.into_any(),
                                                }}
                                            </div>
                                        </div>
                                    </For>
                                </div>
                            </Card>
                        </Show>
                    }.into_any()
                }
            }}
        </Show>
    }
}
