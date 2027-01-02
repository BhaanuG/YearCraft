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
    let date_label = StoredValue::new(today.format("%A, %d %B %Y").to_string());
    let date_label_dash = date_label.get_value();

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
    let refresh = RwSignal::new(0_u32);
    Effect::new(move |_| {
        let generation = refresh.get();
        if let Some(owner) = auth.user_id.get() {
            api::spawn(async move {
                if let Ok(snap) =
                    api::get_json::<DashboardSnapshot>(&format!("/api/dashboard?date={today}"))
                        .await
                {
                    if auth.user_id.get_untracked() == Some(owner)
                        && refresh.try_get_untracked() == Some(generation)
                    {
                        set_snapshot.set(Some(snap));
                    }
                }
            });
        } else {
            set_snapshot.set(None);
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
            format!("{base}.rs")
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
                <Show
                    when=move || auth.auth_checked.get()
                    fallback=|| view! { <crate::components::WorkspaceLoader/> }
                >
                <AmbientScene3D/>
                <div class="yc-editorial-home">
                    <section class="yc-ed-hero">
                        <div class="yc-ed-meta">
                            <span>{date_label.get_value()}</span>
                            <span class="yc-ed-sep">"·"</span>
                            <span class="yc-ed-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                        </div>
                        <h1 class="yc-ed-title">"A quieter way to shape your year."</h1>
                        <p class="yc-ed-lead">
                            "YearCraft is a calm personal planner for 2027 — bringing daily focus, habits, health, goals, finances, and reflection into one private space."
                        </p>
                        <div class="yc-ed-actions">
                            <a href="/Sign-Up.rs" class="yc-btn yc-btn-primary yc-btn-lg">"Start your 2027"</a>
                            <a href="/Sign-In.rs" class="yc-btn yc-btn-lg yc-btn-ghost">"Sign in →"</a>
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
                </Show>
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

            <super::search::SearchRecords/>
            <super::search::Capture refresh snapshot/>
            {move || match snapshot.get() {
                None => view! {
                    <div class="yc-empty">"Loading your workspace overview..."</div>
                }.into_any(),
                Some(snap) => {
                    let cur = snap.currency.clone();
                    let show=|name:&str|!snap.hidden_home.iter().any(|v|v==name);
                    let goal_sig = Signal::derive(move || snap.overall_goal_progress);
                    view! {
                        <HomeSetup hidden=snap.hidden_home.clone() first=!snap.onboarding_completed refresh/>
                        <div class="yc-kpi-grid">
                            {show("Tasks").then(||view!{
                            <a href=move || route_for("/Today") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">"Tasks"</div>
                                <div class="yc-kpi-value">{snap.open_tasks}</div>
                                <div class="yc-subtle yc-num">{format!("{} completed today", snap.completed_tasks_today)}</div>
                            </a>
                            })}
                            {show("Habits").then(||view!{
                            <a href=move || route_for("/Today") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">"Habits"</div>
                                <div class="yc-kpi-value">{format!("{}/{}", snap.habits_done_today, snap.active_habits)}</div>
                                <div class="yc-subtle">"checked off today"</div>
                            </a>
                            })}
                            {show("Finances").then(||view!{
                            <a href=move || route_for("/Finances") class="yc-card yc-card-tight" style="text-decoration:none;color:inherit">
                                <div class="yc-eyebrow">{format!("Balance ({})", cur)}</div>
                                <div class="yc-kpi-value">{format_money(snap.finance_summary.net_balance, &cur)}</div>
                                <div class="yc-subtle yc-num">{format!("{} in · {} out", format_money(snap.finance_summary.total_income, &cur), format_money(snap.finance_summary.total_expenses, &cur))}</div>
                            </a>
                            })}
                        </div>

                        <div class="yc-today-grid">
                            <div class="yc-stack" style="gap:18px">
                                {show("Goals").then(||view!{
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
                                })}

                                {show("Calendar").then(||view!{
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
                                })}
                            </div>

                            <div class="yc-stack" style="gap:18px">
                                {show("Wellness").then(||view!{
                                <Card class="yc-card-tight">
                                    <div class="yc-row-between">
                                        <h3>"Wellness Today"</h3>
                                        <a href=move || route_for("/Health") class="yc-ed-row-link">"Open →"</a>
                                    </div>
                                    <div class="yc-stack yc-mt-2" style="gap:8px">
                                        <div class="yc-row-between"><span class="yc-muted">"Water"</span><span class="yc-num" style="font-weight:600">{move || format!("{}/{} glasses", snap.water_today, auth.targets.get().water_target_glasses)}</span></div>
                                        <div class="yc-row-between"><span class="yc-muted">"Steps"</span><span class="yc-num" style="font-weight:600">{snap.steps_today}</span></div>
                                        <div class="yc-row-between"><span class="yc-muted">"Sleep"</span><span class="yc-num" style="font-weight:600">{snap.sleep_hours_today.map(|h| format!("{h}h")).unwrap_or_else(|| "—".into())}</span></div>
                                    </div>
                                </Card>
                                })}

                                {show("Journal").then(||view!{
                                <Card class="yc-card-tight">
                                    <h3>"Today's Journal"</h3>
                                    <p class="yc-muted yc-mt-1" style="line-height:1.6">
                                        {snap.latest_journal_excerpt.unwrap_or_else(|| "No journal entry yet today. Capture a quick reflection when you're ready.".into())}
                                    </p>
                                    <div class="yc-mt-2">
                                        <a href=move || route_for("/Today") class="yc-ed-row-link">"Write in Today →"</a>
                                    </div>
                                </Card>
                                })}
                            </div>
                        </div>

                        {show("Insights").then(||view!{
                        <Insights full=false/>
                        })}
                    }.into_any()
                }
            }}
        </Show>
    }
}

#[derive(Clone, Default, serde::Deserialize)]
struct History {
    history: Vec<PastInsight>,
    reviews: Vec<Review>,
}
#[derive(Clone, serde::Deserialize)]
struct Review {
    period: String,
    starts_on: chrono::NaiveDate,
    ends_before: chrono::NaiveDate,
    completed_tasks: i64,
    focus_minutes: i64,
    milestones: Option<i64>,
}
#[derive(Clone, serde::Deserialize)]
struct PastInsight {
    id: String,
    operation: Option<String>,
    previous_value: Option<String>,
    result_name: Option<String>,
    undone: bool,
    reversible: bool,
    status: String,
    generated_at: chrono::DateTime<chrono::Utc>,
    payload: Recommendation,
}

#[component]
pub fn Insights(full: bool) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (recommendations, set_recommendations) = signal(Vec::<Recommendation>::new());
    let history = RwSignal::new(History::default());
    let predictions = RwSignal::new(Option::<serde_json::Value>::None);
    let reload = RwSignal::new(0u64);
    let essential = RwSignal::new(false);
    let state = RwSignal::new("Loading insights…");
    let category = RwSignal::new(String::new());
    let priority = RwSignal::new(String::new());
    let matches = move |r: &Recommendation| {
        (category.get().is_empty() || category.get() == r.category.label())
            && (priority.get().is_empty() || priority.get() == r.urgency.label())
    };
    let filtered = move || {
        recommendations
            .get()
            .into_iter()
            .filter(matches)
            .take(if essential.get() {
                1
            } else if full {
                usize::MAX
            } else {
                3
            })
            .collect::<Vec<_>>()
    };
    Effect::new(move |_| {
        let generation = reload.get();
        let owner = auth.user_id.get();
        set_recommendations.set(vec![]);
        history.set(History::default());
        state.set("Loading insights…");
        if owner.is_none() {
            return;
        }
        api::spawn(async move {
            let active =
                api::get_json::<Vec<Recommendation>>("/api/intelligence/recommendations").await;
            let past = if full {
                api::get_json::<History>("/api/intelligence/history").await
            } else {
                Ok(History::default())
            };
            if auth.user_id.get_untracked() != owner
                || reload.try_get_untracked() != Some(generation)
            {
                return;
            }
            match (active, past) {
                (Ok(items), Ok(records)) => {
                    set_recommendations.set(items);
                    history.set(records);
                    state.set("")
                }
                _ => state.set("Insights are temporarily unavailable."),
            }
        });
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
                if status == "viewed" {
                    return;
                }
                set_recommendations.update(|l| l.retain(|r| r.key != key));
                if full {
                    reload.update(|n| *n += 1)
                }
                auth.show_toast(match status {
                    "undo" => "Change undone.",
                    "accepted" => "Task added to Today.",
                    "milestone" => "Milestone added.",
                    "event" => "Reminder added to Calendar.",
                    "routine" => "Weekly target updated.",
                    "deadline" => "Savings deadline updated.",
                    "snoozed" => "Snoozed for 24 hours.",
                    _ => "Suggestion dismissed.",
                })
            } else {
                auth.show_toast(if status == "undo" {
                    "Could not undo. The record may have changed or be in use."
                } else {
                    "Check the input and refresh before trying again."
                })
            }
        });
    };

    view! {
        <Card class="yc-insights-panel">
            <div class="yc-card-head">
                <div>
                    <h2><a href="/Insights.rs">"Insights & next steps"</a></h2>
                    <p class="yc-subtle yc-mt-1">"Review contextual suggestions, compare plans, and track past decisions."</p>
                </div>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| reload.update(|n| *n += 1)>"Refresh"</button>
            </div>
            <div class="yc-insights-sections yc-mt-2">
                <super::planning::Planner full reload essential/>
            </div>
            <Show when=move || full && !essential.get()>
                <div class="yc-insights-filters yc-mt-3">
                    <label class="yc-field">
                        <span>"Area"</span>
                        <select class="yc-select" on:change=move |ev| category.set(event_target_value(&ev))>
                            <option value="">"All areas"</option>
                            <option>"Goals"</option><option>"Schedule"</option><option>"Finances"</option>
                            <option>"Habits"</option><option>"Wellness"</option>
                        </select>
                    </label>
                    <label class="yc-field">
                        <span>"Priority"</span>
                        <select class="yc-select" on:change=move |ev| priority.set(event_target_value(&ev))>
                            <option value="">"All priorities"</option>
                            <option>"Action suggested"</option><option>"Heads up"</option><option>"Insight"</option>
                        </select>
                    </label>
                </div>
            </Show>
            <Show when=move || !state.get().is_empty() || filtered().is_empty()>
                <div role="status" class="yc-insights-status yc-mt-2">
                    {move || if state.get().is_empty() && filtered().is_empty() {
                        "No current suggestions match this view."
                    } else {
                        state.get()
                    }}
                </div>
            </Show>
            <div class="yc-stack yc-mt-2" style="gap:12px;overflow-wrap:anywhere">
    <For each=move || filtered() key=|r| r.key.clone() let:rec>
        <div class="yc-home-step">
            <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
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
            <h3 class="yc-mt-1"><a href=insight_link(&rec.module_href)>{rec.title.clone()}</a></h3>
            <p class="yc-muted yc-mt-1">{rec.observation.clone()}</p>
            <details>
                <summary on:click={let key=rec.key.clone();move |_|send_rec_feedback(key.clone(),"viewed",None)}>"Why this suggestion?"</summary>
                <p>{rec.reason.clone()}</p><p>{rec.supporting_data.clone()}</p><p>{rec.assumptions.clone()}</p>
                <p class="yc-subtle">{rec.as_of.map(|d|format!("As of {d}"))}</p>
            </details>
            <div class="yc-row yc-mt-2">
                {match rec.action.clone() {
                    RecommendationAction::CreateTask { title, due_date } => {
                        let key = rec.key.clone();let milestone_key=key.clone();
                        let (draft,set_draft)=signal(title);
                        view! {
                            <details>
                                <summary>{rec.suggested_action_label.clone()}</summary>
                                <label>"Next step"
                                    <input maxlength="280" prop:value=move ||draft.get() on:input=move |ev|set_draft.set(event_target_value(&ev))/>
                                </label>
                                <p>{due_date.map(|d|format!("Due {d}"))}</p>
                                <button type="button" class="yc-btn yc-btn-sm yc-btn-primary"
                                    disabled=move ||draft.get().trim().is_empty()
                                    on:click=move |_|send_rec_feedback(key.clone(),"accepted",Some(draft.get_untracked()))>
                                    "Confirm task"
                                </button>
                                <button type="button" class="yc-btn yc-btn-sm"
                                    disabled=move ||{draft.get().trim().is_empty()||draft.get().chars().count()>200}
                                    on:click=move |_|send_rec_feedback(milestone_key.clone(),"milestone",Some(draft.get_untracked()))>
                                    "Add as goal milestone instead"
                                </button>
                            </details>
                        }.into_any()
                    }
                    RecommendationAction::CashReview{date}=>{
                        let key=rec.key.clone();let when=RwSignal::new(date.to_string());
                        view!{<details><summary>"Add a calendar reminder"</summary>
                            <label>"Review financial plan"<input type="date" class="yc-input" prop:value=when on:input=move|e|when.set(event_target_value(&e))/></label>
                            <button class="yc-btn" on:click=move |_|send_rec_feedback(key.clone(),"event",Some(when.get_untracked()))>"Confirm review date"</button>
                        </details>}.into_any()
                    }
                    RecommendationAction::Schedule{starts,minutes}=>{
                        let chosen=RwSignal::new(starts[0].clone());
                        let key=rec.key.clone();
                        view!{<details><summary>"Choose a calendar block"</summary>
                            <label>"Start in saved timezone"<select class="yc-select" on:change=move |ev|chosen.set(event_target_value(&ev))>
                                {starts.into_iter().map(|s|view!{<option value=s.clone()>{s.replace('T'," ")}</option>}).collect_view()}
                            </select></label>
                            <button class="yc-btn yc-btn-primary" on:click=move |_|send_rec_feedback(key.clone(),"event",Some(chosen.get_untracked()))>{format!("Schedule {minutes} min")}</button>
                        </details>}.into_any()
                    }
                    RecommendationAction::OpenModule { href, label } => {
                        use yearcraft_shared::intelligence::InsightCategory;
                        let option=match rec.category{
                            InsightCategory::Scheduling if !rec.sources.is_empty() && href=="/Today" && rec.title.contains("overdue")=>Some(("event","Add an all-day reminder called “Review overdue tasks” within one year","date","Confirm reminder")),
                            InsightCategory::Finance if rec.key.starts_with("fin:deadline:") || !api::local_mode()=>Some(("deadline","Choose a later savings deadline. No money will move.","date","Confirm new deadline")),
                            InsightCategory::Habit if rec.routine_limit.unwrap_or(0)>1=>Some(("routine","Reduce the weekly target shown in the explanation","number","Confirm weekly target")),
                            _=>None
                        };
                        let key=rec.key.clone();
                        view! {
                            <a href=insight_link(&href) class="yc-btn yc-btn-sm">{label}</a>
                            {option.map(|(kind,prompt,field,confirm)|{
                                let input=RwSignal::new(String::new());
                                view!{
                                    <details>
                                        <summary>{prompt}</summary>
                                        <p>{rec.supporting_data.clone()}</p>
                                        <form on:submit=move |ev:leptos::ev::SubmitEvent|{ev.prevent_default();send_rec_feedback(key.clone(),kind,Some(input.get_untracked()))}>
                                            <label>{if kind=="routine"{"Days per week"}else{"Date"}}
                                                <input class="yc-input" required type=field min=if kind=="routine"{"1".to_owned()}else{rec.as_of.map(|d|d.to_string()).unwrap_or_default()} max=rec.routine_limit.map(|n|(n-1).to_string()) on:input=move |ev|input.set(event_target_value(&ev))/>
                                            </label>
                                            <button type="submit" class="yc-btn yc-btn-sm">{confirm}</button>
                                        </form>
                                    </details>
                                }
                            })}
                        }.into_any()
                    },
                }}
            </div>
        </div>
    </For>
            </div>
            <Show when=move || full && !essential.get()>
                <div class="yc-insights-history yc-mt-3">
                    <details>
                        <summary>"Completed periods"</summary>
                        <p class="yc-muted yc-mt-1">"Snapshots use task completion dates and focus start dates in your saved timezone. Breaks and later edits are excluded. Zero means no qualifying records at review time."</p>
                        {move || history.get().reviews.into_iter().map(|r| view! {
                            <p class="yc-mt-1 yc-num">{format!("Last {} · {} to {} · {} tasks completed · {} focus minutes", r.period, r.starts_on, r.ends_before.pred_opt().unwrap_or(r.ends_before), r.completed_tasks, r.focus_minutes)}</p>
                            {r.milestones.map(|n| view! { <p class="yc-subtle yc-num">{format!("{n} milestones completed")}</p> })}
                        }).collect_view()}
                    </details>
                    <details
                        class="yc-mt-2"
                        on:toggle=move |_| {
                            if predictions.get_untracked().is_none() {
                                api::spawn(async move {
                                    if let Ok(data) = api::get_json::<serde_json::Value>("/api/intelligence/predictions").await {
                                        predictions.set(Some(data));
                                    }
                                });
                            }
                        }
                    >
                        <summary>"Prediction accuracy & evidence"</summary>
                        <p class="yc-subtle yc-mt-1">
                            "Signed error = predicted − actual (positive means over-predicted). YearCraft never displays fabricated accuracy percentages."
                        </p>
                        {move || match predictions.get() {
                            None => view! {
                                <div class="yc-insights-status yc-mt-2">"Loading prediction records…"</div>
                            }.into_any(),
                            Some(data) => {
                                let summaries = data
                                    .get("summaries")
                                    .and_then(|v| v.as_array())
                                    .cloned()
                                    .unwrap_or_default();
                                if summaries.is_empty() {
                                    return view! {
                                        <div class="yc-insights-status yc-mt-2">
                                            "Insufficient data — no matured predictions recorded yet."
                                        </div>
                                    }.into_any();
                                }
                                view! {
                                    <div class="yc-stack yc-mt-2" style="gap:8px">
                                        {summaries.into_iter().map(|s| {
                                            let cat = s.get("category").and_then(|v| v.as_str()).unwrap_or("—").replace('_', " ");
                                            let model = s.get("model_version").and_then(|v| v.as_str()).unwrap_or("—").to_string();
                                            let unit = s.get("unit").and_then(|v| v.as_str()).unwrap_or("currency").to_string();
                                            let eval_n = s.get("evaluated_count").and_then(|v| v.as_i64()).unwrap_or(0);
                                            let pend_n = s.get("pending_count").and_then(|v| v.as_i64()).unwrap_or(0).max(0);
                                            let exp_n = s.get("expired_count").and_then(|v| v.as_i64()).unwrap_or(0);
                                            let ev = s.get("evidence_quality").and_then(|v| v.as_str()).unwrap_or("insufficient_data").replace('_', " ");
                                            let mae = s.get("mae").map(|v| v.to_string()).filter(|x| x != "null").unwrap_or_else(|| "—".into());
                                            let rmse = s.get("rmse").map(|v| v.to_string()).filter(|x| x != "null").unwrap_or_else(|| "—".into());
                                            let bias = s.get("bias").map(|v| v.to_string()).filter(|x| x != "null").unwrap_or_else(|| "—".into());
                                            let comparator=if cat=="savings" {"Unchanged balance"} else {"Last month"};
                                            let baseline=s.get("baseline_mae").filter(|v|!v.is_null()).map(|v|format!(" · {comparator} MAE: {} {unit}",v.to_string().trim_matches('"')));
                                            let unit_lbl = if unit == "minutes" { " min" } else { "" };
                                            view! {
                                                <div class="yc-home-step">
                                                    <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
                                                        <strong style="text-transform:capitalize">{format!("{cat} ({unit})")}</strong>
                                                        <div class="yc-row" style="gap:6px">
                                                            <span class="yc-badge">{model}</span>
                                                            <span class="yc-badge yc-badge-accent">{ev}</span>
                                                        </div>
                                                    </div>
                                                    <div class="yc-subtle yc-num yc-mt-1">
                                                        {format!("Evaluated: {eval_n} · Pending: {pend_n} · Expired: {exp_n} · MAE: {mae}{unit_lbl} · RMSE: {rmse}{unit_lbl} · Bias: {bias}{unit_lbl}")}
                                                        {baseline}
                                                    </div>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }
                        }}
                    </details>
                    <h3 class="yc-mt-3">"Recent history"</h3>
                    <div class="yc-stack yc-mt-2" style="gap:8px">
                        <Show
                            when=move || history.get().history.iter().any(|h| matches(&h.payload))
                            fallback=|| view! {
                                <div class="yc-insights-status">"No recorded insight history yet."</div>
                            }
                        >
                            {move || history.get().history.into_iter().filter(|h| matches(&h.payload)).map(|h| view! {
                                <details>
                                    <summary>{format!("{} · {} · {}", h.generated_at.date_naive(), if h.undone { "undone" } else { &h.status }, h.payload.title)}</summary>
                                    <p class="yc-mt-1">{h.payload.observation}</p>
                                    <p class="yc-subtle yc-mt-1">{h.payload.supporting_data}</p>
                                    <p class="yc-subtle yc-mt-1">{h.payload.assumptions}</p>
                                    {h.reversible.then(|| {
                                        let change = match h.operation.as_deref() {
                                            Some("deadline" | "routine") => format!("Restore {} to {}", h.result_name.unwrap_or_default(), h.previous_value.unwrap_or_default()),
                                            _ => format!("Remove {} “{}”", h.operation.unwrap_or_default(), h.result_name.unwrap_or_default())
                                        };
                                        view! {
                                            <details class="yc-mt-2">
                                                <summary>"Undo change"</summary>
                                                <p class="yc-mt-1">{change}</p>
                                                <p class="yc-subtle yc-mt-1">"Available for seven days if the record is unchanged and unused."</p>
                                                <button type="button" class="yc-btn yc-btn-sm yc-mt-2" on:click=move |_| send_rec_feedback(h.id.clone(), "undo", None)>"Confirm undo"</button>
                                            </details>
                                        }
                                    })}
                                </details>
                            }).collect_view()}
                        </Show>
                    </div>
                </div>
            </Show>
        </Card>
    }
}

// Stored actions use stable module identifiers. Resolve them at the navigation boundary.
fn insight_link(path: &str) -> String {
    match path {
        "/Today" | "/Focus" | "/Health" | "/Goals" | "/Finances" | "/Calendar" | "/Insights" => {
            format!("{path}.rs")
        }
        _ => path.to_owned(),
    }
}

#[component]
fn HomeSetup(hidden: Vec<String>, first: bool, refresh: RwSignal<u32>) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let selected = RwSignal::new(hidden);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let save = move |_| {
        if saving.get_untracked() {
            return;
        }
        let list = selected.get_untracked();
        saving.set(true);
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>("PUT", "/api/dashboard", &list).await {
                Ok(_) => {
                    auth.hidden_modules.set(list);
                    error.set("Home choices saved.".into());
                    refresh.update(|n| *n += 1)
                }
                Err(e) => error.set(e),
            }
            saving.set(false);
        })
    };
    view! {<details open=first>
       <summary>"Set up Home"</summary>
       <p>"Start anywhere. You can close this guide and return later."</p>
       <ul>
       <li><a href="/Goals.rs">"Set a goal or start a course"</a></li>
       <li><a href="/Today.rs">"Choose working hours in Today"</a></li>
       <li><a href="/Finances.rs">"Choose your ledger currency before recording money"</a></li>
    <li><a href="/Settings.rs">"Check time zone and intelligence permissions"</a></li>
       </ul>
       <fieldset disabled=saving><legend>"Show on Home and in navigation"</legend>
       {yearcraft_shared::HOME_SECTIONS.into_iter().map(|name|view!{
       <label><input type="checkbox" prop:checked=move ||selected.with(|v|!v.iter().any(|s|s==name)) on:change=move |ev|{
       let visible=event_target_checked(&ev);
       selected.update(|list|{list.retain(|v|v!=name);if !visible{list.push(name.to_string())}})
       }/>{name}</label>
       }).collect_view()}
       <p>"Matching navigation links and overview sections are hidden. Today remains available for tasks, habits and journal. Records, direct links and analysis permissions stay unchanged."</p>
       <button type="button" class="yc-btn" on:click=save>"Save Home choices"</button>
       </fieldset><p role="status">{error}</p>
       </details>}
}
