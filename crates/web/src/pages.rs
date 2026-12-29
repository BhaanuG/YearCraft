//! YearCraft module pages — Warm Paper & Botanical Ink design system.
//! Every module uses a distinct, purpose-built layout connected directly to Neon PostgreSQL.

use crate::{api, components::Card, AuthState};
use chrono::{Datelike, Local, NaiveDate};
use leptos::prelude::*;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
use yearcraft_shared::{
    calc::{build_year_dots, overall_goal_progress, savings_fill_percent},
    format_money, CalendarEvent, ContentItem, CreateCalendarEventRequest, CreateGoalRequest,
    CreateHabitRequest, CreateTaskRequest, CreateTransactionRequest, CreateWorkoutRequest,
    DailyMood, FinancialTransaction, GoalItem, HabitItem, HealthLog, JournalEntry, MealItem,
    MonthlyReset, MoodLevel, SavingsGoal, SessionInfo, TaskItem, ToggleHabitRequest,
    UpdateGoalProgressRequest, UpsertHealthLogRequest, UpsertJournalRequest, UpsertMoodRequest,
    VisionBoardItem, WorkoutItem, CURRENCIES, WORKOUT_TYPES,
};

#[derive(Serialize)]
struct ToggleCompletedBody {
    completed: bool,
}

#[derive(Serialize)]
struct CreateMealBody {
    logged_on: NaiveDate,
    meal_type: String,
    description: String,
}

#[derive(Serialize)]
struct CheckedBody {
    checked: bool,
}

#[derive(Serialize)]
struct UpsertSavingsBody {
    title: Option<String>,
    target_amount: Decimal,
}

#[derive(Serialize)]
struct CreateContentBody {
    title: String,
    platform: String,
    status: Option<String>,
}

#[derive(Serialize)]
struct StatusBody {
    status: String,
}

#[derive(Serialize)]
struct CreateVisionBody {
    title: String,
    note: String,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct UpsertMonthlyResetBody {
    month_year: String,
    achievements: String,
    challenges: String,
    lessons: String,
    next_priorities: String,
}

#[derive(Serialize)]
struct UpdatePrefsBody {
    display_name: String,
    year_word: String,
    primary_color: String,
    secondary_color: String,
    theme_mode: String,
    scene_preference: Option<String>,
    reduced_motion: bool,
    onboarding_completed: Option<bool>,
}

#[derive(Deserialize)]
struct CreatedId {
    #[allow(dead_code)]
    id: Uuid,
}

fn today_naive() -> NaiveDate {
    Local::now().date_naive()
}

fn time_greeting() -> &'static str {
    let hour = Local::now()
        .format("%H")
        .to_string()
        .parse::<u32>()
        .unwrap_or(9);
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

/// Refined editorial topographical mountain journey (SVG ink-and-paper illustration).
#[component]
pub fn MountainJourney(
    progress: Signal<u8>,
    #[prop(default = false)] compact: bool,
) -> impl IntoView {
    let climber_pos = move || {
        let p = progress.get().min(100) as f32 / 100.0;
        let x = 84.0 + p * 316.0;
        let y = 148.0 - p * 104.0;
        (x, y)
    };
    let h = if compact { "108" } else { "190" };

    view! {
        <svg
            class="yc-mountain-svg"
            viewBox="0 0 800 180"
            width="100%"
            height=h
            preserveAspectRatio="xMidYMax slice"
            role="img"
            aria-label="Annual goal ascent progress"
        >
            <defs>
                <linearGradient id="ycPaperSky" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#eceae2"/>
                    <stop offset="100%" stop-color="#f7f6f2"/>
                </linearGradient>
                <linearGradient id="ycRidgeFar" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#c9c6b9"/>
                    <stop offset="100%" stop-color="#e7e4da"/>
                </linearGradient>
                <linearGradient id="ycRidgeMain" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#3e6b54"/>
                    <stop offset="100%" stop-color="#264a38"/>
                </linearGradient>
                <linearGradient id="ycRidgeMist" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#6c8f7b" stop-opacity="0.72"/>
                    <stop offset="100%" stop-color="#d5ded8" stop-opacity="0.25"/>
                </linearGradient>
            </defs>
            <rect width="800" height="180" fill="url(#ycPaperSky)"/>
            // Quiet sun disc
            <circle cx="645" cy="52" r="24" fill="#d9a566" fill-opacity="0.28"/>
            <circle cx="645" cy="52" r="14" fill="#d9a566" fill-opacity="0.48"/>
            // Distant contour ridge
            <path d="M0,180 L0,126 Q110,92 215,120 T470,96 T710,118 L800,104 L800,180 Z" fill="url(#ycRidgeFar)"/>
            // Mid ridge
            <path d="M0,180 L140,116 L270,136 L400,44 L540,124 L670,96 L800,138 L800,180 Z" fill="url(#ycRidgeMist)"/>
            // Main peak
            <polygon points="56,180 400,42 720,180" fill="url(#ycRidgeMain)"/>
            // Shaded eastern face
            <polygon points="400,42 720,180 432,180" fill="#1b3428" fill-opacity="0.32"/>
            // Crisp snow cap
            <polygon points="354,61 400,42 448,63 422,70 400,58 378,70" fill="#f7f6f2" fill-opacity="0.92"/>
            // Contour lines for editorial texture
            <path d="M190,156 Q290,130 390,148" fill="none" stroke="#f7f6f2" stroke-opacity="0.16" stroke-width="1"/>
            <path d="M235,128 Q325,104 415,122" fill="none" stroke="#f7f6f2" stroke-opacity="0.16" stroke-width="1"/>
            // Climbing trail
            <path d="M84,148 Q200,122 278,96 T400,44" fill="none" stroke="#f7f6f2" stroke-width="2" stroke-dasharray="4 6" stroke-linecap="round" stroke-opacity="0.88"/>
            // Summit pennant
            <line x1="400" y1="42" x2="400" y2="20" stroke="#1f1f1c" stroke-width="1.8"/>
            <polygon points="400,20 420,26 400,32" fill="#b4533c"/>
            // Climber marker
            <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="11" fill="#f7f6f2" fill-opacity="0.35"/>
            <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="6.5" fill="#b4533c" stroke="#f7f6f2" stroke-width="2.5"/>
        </svg>
    }
}

/// Illustrated Mason Savings Jar SVG with liquid level, glass neck, lid, and measurement ticks.
#[component]
fn SavingsJarIllustration(percent: Signal<Decimal>) -> impl IntoView {
    let liquid_h = move || {
        let p = percent
            .get()
            .to_string()
            .parse::<f32>()
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);
        p * 1.12
    };
    let liquid_y = move || 168.0 - liquid_h();

    view! {
        <svg viewBox="0 0 140 190" width="128" height="174" role="img" aria-label="Savings progress jar">
            <defs>
                <clipPath id="ycJarClip">
                    <path d="M30,66 Q30,52 44,50 L96,50 Q110,52 110,66 L112,158 Q112,172 96,172 L44,172 Q28,172 28,158 Z"/>
                </clipPath>
                <linearGradient id="ycJarWater" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#5b9277"/>
                    <stop offset="100%" stop-color="#2d5a43"/>
                </linearGradient>
            </defs>
            // Lid
            <rect x="40" y="18" width="60" height="14" rx="4" fill="#c9c2b2" stroke="#8f8776" stroke-width="1.5"/>
            <rect x="44" y="32" width="52" height="10" rx="2" fill="#e5e0d4" stroke="#8f8776" stroke-width="1.5"/>
            // Jar outer body
            <path
                d="M30,66 Q30,52 44,50 L96,50 Q110,52 110,66 L112,158 Q112,172 96,172 L44,172 Q28,172 28,158 Z"
                fill="#f4f2ed"
                stroke="#8f8776"
                stroke-width="2"
            />
            // Liquid fill clipped to jar interior
            <g clip-path="url(#ycJarClip)">
                <rect x="24" y=liquid_y width="92" height=liquid_h fill="url(#ycJarWater)" fill-opacity="0.86"/>
                <ellipse cx="70" cy=liquid_y rx="44" ry="4.5" fill="#7cb197" fill-opacity="0.72"/>
            </g>
            // Measurement tick marks
            <line x1="36" y1="140" x2="46" y2="140" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            <line x1="36" y1="112" x2="48" y2="112" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            <line x1="36" y1="84" x2="46" y2="84" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            // Subtle glass reflection
            <path d="M98,66 L99,154" fill="none" stroke="#ffffff" stroke-width="3" stroke-linecap="round" stroke-opacity="0.65"/>
        </svg>
    }
}

/// Circular progress ring for Apple Health-inspired wellness metrics.
#[component]
fn ActivityRing(percent: Signal<u8>, color: &'static str, label: Signal<String>) -> impl IntoView {
    let radius = 32.0f32;
    let circumference = 2.0 * std::f32::consts::PI * radius;
    let dash_offset = move || circumference * (1.0 - (percent.get().min(100) as f32 / 100.0));

    view! {
        <div class="yc-ring-wrap">
            <svg viewBox="0 0 78 78" width="78" height="78" style="transform:rotate(-90deg)">
                <circle cx="39" cy="39" r=radius fill="none" stroke="var(--yc-border)" stroke-width="7"/>
                <circle
                    cx="39"
                    cy="39"
                    r=radius
                    fill="none"
                    stroke=color
                    stroke-width="7"
                    stroke-linecap="round"
                    stroke-dasharray=circumference
                    stroke-dashoffset=dash_offset
                />
            </svg>
            <div class="yc-ring-value">{label}</div>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 1. TODAY — Asymmetric Editorial Daily Planner
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn TodayPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let date_label = today.format("%A, %d %B %Y").to_string();

    let (tasks, set_tasks) = signal(Vec::<TaskItem>::new());
    let (task_input, set_task_input) = signal(String::new());
    let (habits, set_habits) = signal(Vec::<HabitItem>::new());
    let (habit_input, set_habit_input) = signal(String::new());
    let (habit_filter, set_habit_filter) = signal("all");
    let (selected_mood, set_selected_mood) = signal(Option::<MoodLevel>::None);
    let (water, set_water) = signal(0i16);
    let (journal, set_journal) = signal(String::new());
    let (saving_journal, set_saving_journal) = signal(false);

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<TaskItem>>("/api/tasks").await {
                    set_tasks.set(list);
                }
                if let Ok(list) =
                    api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await
                {
                    set_habits.set(list);
                }
                if let Ok(moods) =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={}", today.year()))
                        .await
                {
                    if let Some(m) = moods.into_iter().find(|x| x.logged_on == today) {
                        set_selected_mood.set(Some(m.mood));
                    }
                }
                if let Ok(Some(j)) =
                    api::get_json::<Option<JournalEntry>>(&format!("/api/journal?date={today}"))
                        .await
                {
                    set_journal.set(j.content);
                }
                if let Ok(Some(h)) =
                    api::get_json::<Option<HealthLog>>(&format!("/api/health-logs?date={today}"))
                        .await
                {
                    set_water.set(h.water_glasses);
                }
            });
        } else {
            set_tasks.set(Vec::new());
            set_habits.set(Vec::new());
            set_selected_mood.set(None);
            set_water.set(0);
            set_journal.set(String::new());
        }
    });

    let done_habits = move || habits.get().iter().filter(|h| h.completed_today).count();
    let total_habits = move || habits.get().len();
    let habit_pct = move || {
        (done_habits() * 100)
            .checked_div(total_habits())
            .unwrap_or(0) as u8
    };

    let add_task = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let text = task_input.get().trim().to_string();
        if text.is_empty() {
            return;
        }
        api::spawn(async move {
            let body = CreateTaskRequest {
                title: text,
                notes: None,
                priority: Some(1),
                due_date: Some(today),
            };
            match api::send_json::<_, TaskItem>("POST", "/api/tasks", &body).await {
                Ok(t) => {
                    set_tasks.update(|l| l.insert(0, t));
                    set_task_input.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let add_habit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let text = habit_input.get().trim().to_string();
        if text.is_empty() {
            return;
        }
        api::spawn(async move {
            let body = CreateHabitRequest {
                name: text,
                icon: None,
                color: None,
                target_per_week: Some(7),
            };
            match api::send_json::<_, CreatedId>("POST", "/api/habits", &body).await {
                Ok(_) => {
                    set_habit_input.set(String::new());
                    if let Ok(list) =
                        api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await
                    {
                        set_habits.set(list);
                    }
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let set_mood = move |m: MoodLevel| {
        set_selected_mood.set(Some(m));
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        api::spawn(async move {
            let body = UpsertMoodRequest {
                logged_on: today,
                mood: m,
                note: None,
            };
            if let Err(e) = api::send_json::<_, DailyMood>("PUT", "/api/mood", &body).await {
                auth.show_toast(e);
            } else {
                auth.show_toast(format!("Logged mood: {}", m.label()));
            }
        });
    };

    let save_water = move |val: i16| {
        let v = val.clamp(0, 8);
        set_water.set(v);
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        api::spawn(async move {
            let body = UpsertHealthLogRequest {
                logged_on: today,
                water_glasses: v,
                sleep_hours: None,
                sleep_quality: None,
                steps: 0,
                notes: None,
            };
            let _ = api::send_json::<_, HealthLog>("PUT", "/api/health-logs", &body).await;
        });
    };

    let save_journal = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let content = journal.get();
        set_saving_journal.set(true);
        api::spawn(async move {
            let body = UpsertJournalRequest {
                entry_date: today,
                title: "Daily Reflection".into(),
                content,
            };
            match api::send_json::<_, JournalEntry>("PUT", "/api/journal", &body).await {
                Ok(_) => auth.show_toast("Journal saved."),
                Err(e) => auth.show_toast(e),
            }
            set_saving_journal.set(false);
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">{date_label}</div>
                <h1>{move || {
                    let n = auth.display_name.get();
                    if n.trim().is_empty() { time_greeting().to_string() } else { format!("{}, {}", time_greeting(), n.trim()) }
                }}</h1>
            </div>
            <div class="yc-row">
                <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% habits today", habit_pct())}</span>
            </div>
        </header>

        <div class="yc-today-grid">
            <div class="yc-stack" style="gap:20px">
                <Card>
                    <div class="yc-card-head">
                        <h2>"Focus & Tasks"</h2>
                        <span class="yc-subtle yc-num">{move || format!("{} items", tasks.get().len())}</span>
                    </div>
                    <form class="yc-inline-form" on:submit=add_task>
                        <input type="text" class="yc-input" placeholder="What deserves your focus today?" prop:value=task_input on:input=move |ev| set_task_input.set(event_target_value(&ev))/>
                        <button type="submit" class="yc-btn yc-btn-primary">"Add task"</button>
                    </form>
                    <div class="yc-mt-2">
                        <Show
                            when=move || !tasks.get().is_empty()
                            fallback=|| view! {
                                <div class="yc-empty">
                                    <div class="yc-empty-title">"A clear slate"</div>
                                    "Add the one or two things that would make today meaningful."
                                </div>
                            }
                        >
                            <ul class="yc-list">
                                <For each=move || tasks.get() key=|t| (t.id, t.completed) let:task>
                                    <li class="yc-task-row">
                                        <label class="yc-check-label">
                                            <input
                                                type="checkbox"
                                                class="yc-checkbox"
                                                prop:checked=task.completed
                                                on:change=move |_| {
                                                    let tid = task.id;
                                                    let next = !task.completed;
                                                    api::spawn(async move {
                                                        if let Ok(updated) = api::send_json::<_, TaskItem>("PATCH", &format!("/api/tasks/{tid}"), &ToggleCompletedBody { completed: next }).await {
                                                            set_tasks.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == tid) { *x = updated; } });
                                                        }
                                                    });
                                                }
                                            />
                                            <span class=if task.completed { "yc-done" } else { "" }>{task.title.clone()}</span>
                                        </label>
                                        <button type="button" class="yc-icon-btn" aria-label="Delete task" on:click=move |_| {
                                            let tid = task.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/tasks/{tid}")).await.is_ok() {
                                                    set_tasks.update(|l| l.retain(|x| x.id != tid));
                                                }
                                            });
                                        }>"×"</button>
                                    </li>
                                </For>
                            </ul>
                        </Show>
                    </div>
                </Card>

                <Card>
                    <div class="yc-card-head">
                        <h2>"Daily Journal"</h2>
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" disabled=saving_journal on:click=save_journal>
                            {move || if saving_journal.get() { "Saving..." } else { "Save entry" }}
                        </button>
                    </div>
                    <textarea
                        class="yc-textarea yc-textarea-editorial"
                        rows="5"
                        placeholder="Write a few honest lines about today — a win, a thought, or what you're grateful for."
                        prop:value=journal
                        on:input=move |ev| set_journal.set(event_target_value(&ev))
                    ></textarea>
                </Card>
            </div>

            <div class="yc-stack" style="gap:18px">
                <Card class="yc-card-tight">
                    <div class="yc-card-head">
                        <h3>"Habits"</h3>
                        <div class="yc-seg">
                            <button type="button" class=move || if habit_filter.get() == "all" { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_habit_filter.set("all")>"All"</button>
                            <button type="button" class=move || if habit_filter.get() == "todo" { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_habit_filter.set("todo")>"Open"</button>
                        </div>
                    </div>
                    <form class="yc-inline-form" on:submit=add_habit>
                        <input type="text" class="yc-input" placeholder="New daily habit..." prop:value=habit_input on:input=move |ev| set_habit_input.set(event_target_value(&ev))/>
                        <button type="submit" class="yc-btn yc-btn-sm">"Add"</button>
                    </form>
                    <Show
                        when=move || !habits.get().is_empty()
                        fallback=|| view! { <p class="yc-subtle yc-mt-2">"No habits yet. Build small daily rituals."</p> }
                    >
                        <ul class="yc-list yc-mt-1">
                            <For
                                each=move || {
                                    let f = habit_filter.get();
                                    habits.get().into_iter().filter(|h| f == "all" || !h.completed_today).collect::<Vec<_>>()
                                }
                                key=|h| (h.id, h.completed_today, h.current_streak)
                                let:habit
                            >
                                <li class="yc-task-row">
                                    <label class="yc-check-label">
                                        <input type="checkbox" class="yc-checkbox" prop:checked=habit.completed_today on:change=move |_| {
                                            let hid = habit.id;
                                            let next = !habit.completed_today;
                                            api::spawn(async move {
                                                let body = ToggleHabitRequest { logged_on: today, completed: next };
                                                if api::send_json::<_, serde_json::Value>("PUT", &format!("/api/habits/{hid}/toggle"), &body).await.is_ok() {
                                                    if let Ok(list) = api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await {
                                                        set_habits.set(list);
                                                    }
                                                }
                                            });
                                        }/>
                                        <span class=if habit.completed_today { "yc-done" } else { "" }>{habit.name.clone()}</span>
                                    </label>
                                    <div class="yc-row" style="gap:6px">
                                        <div class="yc-habit-dots">
                                            {habit.week_dots.iter().map(|d| view! { <span class=if *d { "yc-habit-dot done" } else { "yc-habit-dot" }></span> }).collect_view()}
                                        </div>
                                        <button type="button" class="yc-icon-btn" aria-label="Delete habit" on:click=move |_| {
                                            let hid = habit.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/habits/{hid}")).await.is_ok() {
                                                    set_habits.update(|l| l.retain(|x| x.id != hid));
                                                }
                                            });
                                        }>"×"</button>
                                    </div>
                                </li>
                            </For>
                        </ul>
                    </Show>
                </Card>

                <Card class="yc-card-tight">
                    <div class="yc-card-head">
                        <h3>"How are you feeling?"</h3>
                    </div>
                    <div class="yc-mood-grid">
                        {MoodLevel::ALL.into_iter().map(|m| view! {
                            <button
                                type="button"
                                class=move || if selected_mood.get() == Some(m) { "yc-mood-tile active" } else { "yc-mood-tile" }
                                style=format!("--mood-color: {}", m.color_hex())
                                on:click=move |_| set_mood(m)
                            >
                                <span class="yc-mood-swatch"></span>
                                <span>{m.label()}</span>
                            </button>
                        }).collect_view()}
                    </div>
                </Card>

                <Card class="yc-card-tight">
                    <div class="yc-row-between">
                        <h3>"Water"</h3>
                        <span class="yc-subtle yc-num">{move || format!("{} / 8 glasses", water.get())}</span>
                    </div>
                    <div class="yc-water-glasses">
                        {(1..=8i16).map(|n| {
                            let label = format!("Set water to {n} glasses");
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if water.get() >= n {
                                            "yc-glass-cup filled"
                                        } else {
                                            "yc-glass-cup"
                                        }
                                    }
                                    aria-label=label
                                    on:click=move |_| save_water(n)
                                ></button>
                            }
                        }).collect_view()}
                    </div>
                </Card>

                <Card class="yc-card-tight">
                    <div class="yc-row-between" style="margin-bottom:8px">
                        <h3>"Today's Climb"</h3>
                        <span class="yc-subtle yc-num">{move || format!("{}/{}", done_habits(), total_habits())}</span>
                    </div>
                    <MountainJourney progress=Signal::derive(habit_pct) compact=true/>
                </Card>
            </div>
        </div>
    }
}

// 2. CALENDAR — Split Month Grid + Selected-Day Agenda
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn CalendarPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (year, set_year) = signal(today.year());
    let (month, set_month) = signal(today.month());
    let (selected_day, set_selected_day) = signal(today.day());
    let (events, set_events) = signal(Vec::<CalendarEvent>::new());
    let (event_input, set_event_input) = signal(String::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await
                {
                    set_events.set(list);
                }
            });
        } else {
            set_events.set(Vec::new());
        }
    });

    let month_label = move || {
        NaiveDate::from_ymd_opt(year.get(), month.get(), 1)
            .map(|d| d.format("%B %Y").to_string())
            .unwrap_or_default()
    };

    let selected_date = move || {
        let max_d = yearcraft_shared::calc::days_in_month(year.get(), month.get());
        NaiveDate::from_ymd_opt(year.get(), month.get(), selected_day.get().min(max_d))
            .unwrap_or(today)
    };

    let add_event = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let text = event_input.get().trim().to_string();
        if text.is_empty() {
            return;
        }
        let date = selected_date();
        api::spawn(async move {
            let body = CreateCalendarEventRequest {
                title: text,
                description: None,
                event_date: date,
                start_time: None,
                end_time: None,
                category: Some("general".into()),
                color: None,
                all_day: Some(true),
            };
            match api::send_json::<_, CalendarEvent>("POST", "/api/calendar/events", &body).await {
                Ok(created) => {
                    set_events.update(|l| l.push(created));
                    set_event_input.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Schedule"</div>
                <h1>{month_label}</h1>
            </div>
            <div class="yc-row">
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                    if month.get() == 1 { set_month.set(12); set_year.update(|y| *y -= 1); } else { set_month.update(|m| *m -= 1); }
                }>"← Prev"</button>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                    set_year.set(today.year()); set_month.set(today.month()); set_selected_day.set(today.day());
                }>"Today"</button>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                    if month.get() == 12 { set_month.set(1); set_year.update(|y| *y += 1); } else { set_month.update(|m| *m += 1); }
                }>"Next →"</button>
            </div>
        </header>

        <div class="yc-cal-layout">
            <Card>
                <div class="yc-cal-weekdays">
                    {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].into_iter().map(|d| view! { <span>{d}</span> }).collect_view()}
                </div>
                <div class="yc-cal-days">
                    {move || {
                        let y = year.get();
                        let m = month.get();
                        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
                        let offset = first.weekday().num_days_from_monday();
                        let max_d = yearcraft_shared::calc::days_in_month(y, m);
                        let mut cells = Vec::new();
                        for _ in 0..offset { cells.push(None); }
                        for d in 1..=max_d { cells.push(Some(d)); }
                        cells.into_iter().map(|opt| match opt {
                            None => view! { <div></div> }.into_any(),
                            Some(d) => {
                                let is_today = y == today.year() && m == today.month() && d == today.day();
                                let is_sel = d == selected_day.get();
                                let cell_date = NaiveDate::from_ymd_opt(y, m, d).unwrap_or(today);
                                let has_ev = events.get().iter().any(|ev| ev.event_date == cell_date);
                                let cls = if is_sel { "yc-cal-day selected" } else if is_today { "yc-cal-day today" } else { "yc-cal-day" };
                                view! {
                                    <button type="button" class=cls on:click=move |_| set_selected_day.set(d)>
                                        <span>{d}</span>
                                        {if has_ev { view! { <span class="yc-cal-pip"></span> }.into_any() } else { view! { <span></span> }.into_any() }}
                                    </button>
                                }.into_any()
                            }
                        }).collect_view()
                    }}
                </div>
            </Card>

            <Card>
                <div class="yc-eyebrow">"Selected Day"</div>
                <h2 class="yc-mt-1">{move || selected_date().format("%A, %d %b").to_string()}</h2>
                <form class="yc-inline-form yc-mt-2" on:submit=add_event>
                    <input type="text" class="yc-input" placeholder="Add event or reminder..." prop:value=event_input on:input=move |ev| set_event_input.set(event_target_value(&ev))/>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-sm">"Add"</button>
                </form>
                <div class="yc-mt-2">
                    <Show
                        when=move || {
                            let target = selected_date();
                            events.get().iter().any(|ev| ev.event_date == target)
                        }
                        fallback=|| view! { <p class="yc-subtle">"Nothing scheduled for this day."</p> }
                    >
                        <ul class="yc-list">
                            <For
                                each=move || {
                                    let target = selected_date();
                                    events.get().into_iter().filter(|ev| ev.event_date == target).collect::<Vec<_>>()
                                }
                                key=|ev| ev.id
                                let:ev_item
                            >
                                <li class="yc-task-row">
                                    <span>{ev_item.title.clone()}</span>
                                    <button type="button" class="yc-icon-btn" on:click=move |_| {
                                        let eid = ev_item.id;
                                        api::spawn(async move {
                                            if api::send_empty("DELETE", &format!("/api/calendar/events/{eid}")).await.is_ok() {
                                                set_events.update(|l| l.retain(|x| x.id != eid));
                                            }
                                        });
                                    }>"×"</button>
                                </li>
                            </For>
                        </ul>
                    </Show>
                </div>
            </Card>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. HEALTH — Progress Rings, Hydration, Workouts & Meals
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn HealthPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (sleep_hrs, set_sleep_hrs) = signal("7.5".to_string());
    let (sleep_quality, set_sleep_quality) = signal(4i16);
    let (water, set_water) = signal(0i16);
    let (steps, set_steps) = signal(0i32);
    let (workout_type, set_workout_type) = signal("Walk".to_string());
    let (duration, set_duration) = signal(30i32);
    let (workouts, set_workouts) = signal(Vec::<WorkoutItem>::new());
    let (meal_input, set_meal_input) = signal(String::new());
    let (meal_type, set_meal_type) = signal("Breakfast".to_string());
    let (meals, set_meals) = signal(Vec::<MealItem>::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(Some(h)) =
                    api::get_json::<Option<HealthLog>>(&format!("/api/health-logs?date={today}"))
                        .await
                {
                    set_water.set(h.water_glasses);
                    set_steps.set(h.steps);
                    if let Some(sh) = h.sleep_hours {
                        set_sleep_hrs.set(sh.to_string());
                    }
                    if let Some(sq) = h.sleep_quality {
                        set_sleep_quality.set(sq);
                    }
                }
                if let Ok(w) = api::get_json::<Vec<WorkoutItem>>("/api/workouts").await {
                    set_workouts.set(w);
                }
                if let Ok(m) = api::get_json::<Vec<MealItem>>("/api/meals").await {
                    set_meals.set(m);
                }
            });
        }
    });

    let persist = move |w: i16, s: i32, sh: String, sq: i16| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let parsed = Decimal::from_str_exact(sh.trim()).ok();
        api::spawn(async move {
            let body = UpsertHealthLogRequest {
                logged_on: today,
                water_glasses: w.clamp(0, 30),
                sleep_hours: parsed,
                sleep_quality: Some(sq.clamp(1, 5)),
                steps: s.max(0),
                notes: None,
            };
            let _ = api::send_json::<_, HealthLog>("PUT", "/api/health-logs", &body).await;
        });
    };

    let water_pct = Signal::derive(move || ((water.get().clamp(0, 8) as u16 * 100) / 8) as u8);
    let steps_pct =
        Signal::derive(move || ((steps.get().clamp(0, 10000) as u32 * 100) / 10000) as u8);
    let sleep_pct = Signal::derive(move || {
        let h = sleep_hrs.get().trim().parse::<f32>().unwrap_or(0.0);
        ((h / 8.0) * 100.0).clamp(0.0, 100.0) as u8
    });

    let log_workout = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let wt = workout_type.get();
        let dur = duration.get();
        api::spawn(async move {
            let body = CreateWorkoutRequest {
                logged_on: today,
                workout_type: wt,
                duration_minutes: dur,
                calories: None,
                notes: None,
            };
            match api::send_json::<_, WorkoutItem>("POST", "/api/workouts", &body).await {
                Ok(c) => set_workouts.update(|l| l.insert(0, c)),
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let add_meal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let desc = meal_input.get().trim().to_string();
        if desc.is_empty() {
            return;
        }
        let mt = meal_type.get();
        api::spawn(async move {
            let body = CreateMealBody {
                logged_on: today,
                meal_type: mt,
                description: desc,
            };
            match api::send_json::<_, MealItem>("POST", "/api/meals", &body).await {
                Ok(c) => {
                    set_meals.update(|l| l.insert(0, c));
                    set_meal_input.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Wellness"</div>
                <h1>"Health & Vitality"</h1>
            </div>
        </header>

        <div class="yc-rings-grid">
            <Card class="yc-ring-card">
                <ActivityRing percent=water_pct color="#3b82a6" label=Signal::derive(move || format!("{}/8", water.get()))/>
                <div>
                    <h3>"Hydration"</h3>
                    <p class="yc-subtle">"Daily goal: 8 glasses"</p>
                    <div class="yc-row yc-mt-1">
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| { let v = (water.get() + 1).min(8); set_water.set(v); persist(v, steps.get(), sleep_hrs.get(), sleep_quality.get()); }>"+1"</button>
                        <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| { set_water.set(0); persist(0, steps.get(), sleep_hrs.get(), sleep_quality.get()); }>"Reset"</button>
                    </div>
                </div>
            </Card>

            <Card class="yc-ring-card">
                <ActivityRing percent=steps_pct color="#2d6a4f" label=Signal::derive(move || format!("{}k", steps.get() / 1000))/>
                <div>
                    <h3>"Movement"</h3>
                    <p class="yc-subtle yc-num">{move || format!("{} / 10,000 steps", steps.get())}</p>
                    <div class="yc-row yc-mt-1">
                        <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| { let s = steps.get() + 1000; set_steps.set(s); persist(water.get(), s, sleep_hrs.get(), sleep_quality.get()); }>"+1k"</button>
                        <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| { set_steps.set(0); persist(water.get(), 0, sleep_hrs.get(), sleep_quality.get()); }>"Reset"</button>
                    </div>
                </div>
            </Card>

            <Card class="yc-ring-card">
                <ActivityRing percent=sleep_pct color="#9a6b2f" label=Signal::derive(move || format!("{}h", sleep_hrs.get()))/>
                <div>
                    <h3>"Sleep"</h3>
                    <div class="yc-row yc-mt-1">
                        <input type="text" class="yc-input" style="width:68px;padding:4px 8px" prop:value=sleep_hrs on:input=move |ev| set_sleep_hrs.set(event_target_value(&ev))/>
                        <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| persist(water.get(), steps.get(), sleep_hrs.get(), sleep_quality.get())>"Save"</button>
                    </div>
                </div>
            </Card>
        </div>

        <div class="yc-health-bottom">
            <Card>
                <h2>"Workouts"</h2>
                <div class="yc-seg yc-seg-wrap yc-mt-2">
                    {WORKOUT_TYPES.into_iter().map(|wt| view! {
                        <button type="button" class=move || if workout_type.get() == wt { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_workout_type.set(wt.to_string())>{wt}</button>
                    }).collect_view()}
                </div>
                <div class="yc-row yc-mt-2">
                    <div class="yc-seg">
                        {[15i32, 30, 45, 60, 90].into_iter().map(|m| view! {
                            <button type="button" class=move || if duration.get() == m { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_duration.set(m)>{format!("{m}m")}</button>
                        }).collect_view()}
                    </div>
                    <button type="button" class="yc-btn yc-btn-primary yc-btn-sm" on:click=log_workout>"Log workout"</button>
                </div>
                <ul class="yc-list yc-mt-2">
                    <For each=move || workouts.get() key=|w| w.id let:w>
                        <li class="yc-task-row">
                            <span>{w.workout_type.clone()}</span>
                            <div class="yc-row">
                                <span class="yc-badge yc-num">{format!("{} min", w.duration_minutes)}</span>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let wid = w.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/workouts/{wid}")).await.is_ok() {
                                            set_workouts.update(|l| l.retain(|x| x.id != wid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </li>
                    </For>
                </ul>
            </Card>

            <Card>
                <h2>"Meals & Groceries"</h2>
                <form class="yc-inline-form yc-mt-2" on:submit=add_meal>
                    <select class="yc-select" on:change=move |ev| set_meal_type.set(event_target_value(&ev))>
                        <option>"Breakfast"</option>
                        <option>"Lunch"</option>
                        <option>"Dinner"</option>
                        <option>"Snack"</option>
                        <option>"Grocery"</option>
                    </select>
                    <input type="text" class="yc-input" placeholder="Add meal or item..." prop:value=meal_input on:input=move |ev| set_meal_input.set(event_target_value(&ev))/>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-sm">"Add"</button>
                </form>
                <ul class="yc-list yc-mt-2">
                    <For each=move || meals.get() key=|m| (m.id, m.checked) let:item>
                        <li class="yc-task-row">
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" prop:checked=item.checked on:change=move |_| {
                                    let mid = item.id;
                                    let next = !item.checked;
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/meals/{mid}"), &CheckedBody { checked: next }).await.is_ok() {
                                            set_meals.update(|l| { if let Some(m) = l.iter_mut().find(|x| x.id == mid) { m.checked = next; } });
                                        }
                                    });
                                }/>
                                <span class=if item.checked { "yc-done" } else { "" }>{item.description.clone()}</span>
                            </label>
                            <div class="yc-row">
                                <span class="yc-badge">{item.meal_type.clone()}</span>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let mid = item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/meals/{mid}")).await.is_ok() {
                                            set_meals.update(|l| l.retain(|x| x.id != mid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </li>
                    </For>
                </ul>
            </Card>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. GOALS — Interactive Mountain Journey + Goal Cards
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn GoalsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (goals, set_goals) = signal(Vec::<GoalItem>::new());
    let (title, set_title) = signal(String::new());
    let (category, set_category) = signal("Personal".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    set_goals.set(list);
                }
            });
        }
    });

    let overall = Signal::derive(move || {
        let vals: Vec<i16> = goals.get().iter().map(|g| g.progress).collect();
        overall_goal_progress(&vals)
    });

    let add_goal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let cat = category.get();
        api::spawn(async move {
            let body = CreateGoalRequest {
                title: t,
                description: None,
                category: Some(cat),
                is_primary: Some(true),
                target_date: None,
            };
            match api::send_json::<_, CreatedId>("POST", "/api/goals", &body).await {
                Ok(_) => {
                    set_title.set(String::new());
                    if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                        set_goals.set(list);
                    }
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"2027 Ascent"</div>
                <h1>"Goals & Milestones"</h1>
            </div>
            <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% overall", overall.get())}</span>
        </header>

        <Card>
            <MountainJourney progress=overall/>
            <form class="yc-inline-form yc-mt-3" on:submit=add_goal>
                <input type="text" class="yc-input" placeholder="Define a meaningful goal for 2027..." prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <select class="yc-select" on:change=move |ev| set_category.set(event_target_value(&ev))>
                    <option>"Personal"</option>
                    <option>"Career"</option>
                    <option>"Health"</option>
                    <option>"Finance"</option>
                    <option>"Creative"</option>
                </select>
                <button type="submit" class="yc-btn yc-btn-primary">"Add goal"</button>
            </form>
        </Card>

        <Show
            when=move || !goals.get().is_empty()
            fallback=|| view! {
                <div class="yc-empty">
                    <div class="yc-empty-title">"Begin your ascent"</div>
                    "Add 2 to 4 meaningful goals to guide your year."
                </div>
            }
        >
            <div class="yc-goals-grid">
                <For each=move || goals.get() key=|g| (g.id, g.progress) let:goal>
                    <Card class="yc-card-tight">
                        <div class="yc-row-between">
                            <span class="yc-badge">{goal.category.clone()}</span>
                            <div class="yc-row" style="gap:4px">
                                <Show when=move || goal.progress == 100>
                                    <span class="yc-badge yc-badge-success">"Complete"</span>
                                </Show>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let gid = goal.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/goals/{gid}")).await.is_ok() {
                                            set_goals.update(|l| l.retain(|x| x.id != gid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </div>
                        <h3 class="yc-mt-2" style="font-size:1.02rem">
                            <a href=format!("/goals/{}", goal.id) style="color:inherit;text-decoration:none">
                                {goal.title.clone()}
                            </a>
                        </h3>
                        <div class="yc-row-between yc-mt-2">
                            <span class="yc-subtle">"Progress"</span>
                            <span class="yc-num" style="font-weight:600;font-size:0.84rem">{format!("{}%", goal.progress)}</span>
                        </div>
                        <div class="yc-progress-track yc-mt-1">
                            <div class="yc-progress-fill" style=format!("width:{}%", goal.progress)></div>
                        </div>
                        <div class="yc-row yc-mt-2">
                            <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                let gid = goal.id;
                                let next = (goal.progress - 10).max(0);
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                        set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                    }
                                });
                            }>"−10%"</button>
                            <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| {
                                let gid = goal.id;
                                let next = (goal.progress + 10).min(100);
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                        set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                    }
                                });
                            }>"+10%"</button>
                        </div>
                    </Card>
                </For>
            </div>
        </Show>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. FINANCES — Executive Ledger, Multi-Currency & Illustrated Savings Jar
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn FinancesPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (txs, set_txs) = signal(Vec::<FinancialTransaction>::new());
    let (category, set_category) = signal(String::new());
    let (amount_str, set_amount_str) = signal(String::new());
    let (is_income, set_is_income) = signal(true);
    let (target_str, set_target_str) = signal("50000.00".to_string());
    let (currency, set_currency) = signal("INR".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<FinancialTransaction>>("/api/finances/transactions").await
                {
                    set_txs.set(list);
                }
                if let Ok(sgs) =
                    api::get_json::<Vec<SavingsGoal>>("/api/finances/savings-goals").await
                {
                    if let Some(first) = sgs.into_iter().next() {
                        set_target_str.set(first.target_amount.round_dp(2).to_string());
                    }
                }
            });
        }
    });

    let totals = move || {
        let mut inc = Decimal::ZERO;
        let mut exp = Decimal::ZERO;
        for tx in txs.get() {
            if tx.is_income {
                inc += tx.amount;
            } else {
                exp += tx.amount;
            }
        }
        (inc, exp, inc - exp)
    };

    let fill_pct = Signal::derive(move || {
        let target = Decimal::from_str_exact(target_str.get().trim()).unwrap_or(Decimal::ZERO);
        let (_, _, net) = totals();
        savings_fill_percent(net, target)
    });

    let add_tx = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let Ok(amt) = Decimal::from_str_exact(amount_str.get().trim()) else {
            auth.show_toast("Please enter a valid amount.");
            return;
        };
        if amt <= Decimal::ZERO {
            auth.show_toast("Amount must be greater than zero.");
            return;
        }
        let cat = category.get().trim().to_string();
        if cat.is_empty() {
            return;
        }
        let inc = is_income.get();
        api::spawn(async move {
            let body = CreateTransactionRequest {
                amount: amt.round_dp(2),
                category: cat,
                is_income: inc,
                description: None,
                occurred_on: today,
            };
            match api::send_json::<_, FinancialTransaction>(
                "POST",
                "/api/finances/transactions",
                &body,
            )
            .await
            {
                Ok(tx) => {
                    set_txs.update(|l| l.insert(0, tx));
                    set_category.set(String::new());
                    set_amount_str.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let save_target = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let Ok(target) = Decimal::from_str_exact(target_str.get().trim()) else {
            auth.show_toast("Please enter a valid savings target.");
            return;
        };
        api::spawn(async move {
            let body = UpsertSavingsBody {
                title: Some("2027 Savings".into()),
                target_amount: target.round_dp(2),
            };
            match api::send_json::<_, SavingsGoal>("PUT", "/api/finances/savings-goals", &body)
                .await
            {
                Ok(_) => auth.show_toast("Savings target updated."),
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Money"</div>
                <h1>"Finances"</h1>
            </div>
            <select class="yc-select" aria-label="Display currency" prop:value=currency on:change=move |ev| set_currency.set(event_target_value(&ev))>
                {CURRENCIES.into_iter().map(|(code, _sym, label, _dp)| view! { <option value=code>{label}</option> }).collect_view()}
            </select>
        </header>

        <div class="yc-kpi-grid">
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Income"</div>
                <div class="yc-kpi-value yc-amount-in">{move || format_money(totals().0, &currency.get())}</div>
            </Card>
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Expenses"</div>
                <div class="yc-kpi-value yc-amount-out">{move || format_money(totals().1, &currency.get())}</div>
            </Card>
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Balance"</div>
                <div class="yc-kpi-value">{move || format_money(totals().2, &currency.get())}</div>
            </Card>
        </div>

        <div class="yc-fin-layout">
            <Card>
                <h2>"Transactions"</h2>
                <form class="yc-inline-form yc-mt-2" on:submit=add_tx>
                    <input type="text" class="yc-input" placeholder="Category (e.g. Salary, Groceries)" prop:value=category on:input=move |ev| set_category.set(event_target_value(&ev))/>
                    <input type="text" class="yc-input" style="max-width:135px" placeholder="Amount" prop:value=amount_str on:input=move |ev| set_amount_str.set(event_target_value(&ev))/>
                    <select class="yc-select" on:change=move |ev| set_is_income.set(event_target_value(&ev) == "income")>
                        <option value="income">"Income"</option>
                        <option value="expense">"Expense"</option>
                    </select>
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <div class="yc-mt-2">
                    <Show
                        when=move || !txs.get().is_empty()
                        fallback=|| view! { <div class="yc-empty">"No transactions recorded yet."</div> }
                    >
                        <ul class="yc-list">
                            <For each=move || txs.get() key=|tx| tx.id let:tx>
                                <li class="yc-task-row">
                                    <div>
                                        <div style="font-weight:500">{tx.category.clone()}</div>
                                        <div class="yc-subtle yc-num">{tx.occurred_on.format("%d %b %Y").to_string()}</div>
                                    </div>
                                    <div class="yc-row">
                                        <span class=if tx.is_income { "yc-amount-in" } else { "yc-amount-out" }>
                                            {move || {
                                                let f = format_money(tx.amount, &currency.get());
                                                if tx.is_income { format!("+{f}") } else { format!("−{f}") }
                                            }}
                                        </span>
                                        <button type="button" class="yc-icon-btn" on:click=move |_| {
                                            let tid = tx.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/finances/transactions/{tid}")).await.is_ok() {
                                                    set_txs.update(|l| l.retain(|x| x.id != tid));
                                                }
                                            });
                                        }>"×"</button>
                                    </div>
                                </li>
                            </For>
                        </ul>
                    </Show>
                </div>
            </Card>

            <Card>
                <div class="yc-row-between">
                    <h2>"Savings Jar"</h2>
                    <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}%", fill_pct.get())}</span>
                </div>
                <div style="display:flex;justify-content:center;padding:16px 0 10px">
                    <SavingsJarIllustration percent=fill_pct/>
                </div>
                <div class="yc-inline-form">
                    <input type="text" class="yc-input" placeholder="Target amount" prop:value=target_str on:input=move |ev| set_target_str.set(event_target_value(&ev))/>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=save_target>"Set goal"</button>
                </div>
            </Card>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 6. CONTENT PLANNER — Kanban Board + Capture Bar
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn ContentPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (items, set_items) = signal(Vec::<ContentItem>::new());
    let (title, set_title) = signal(String::new());
    let (platform, set_platform) = signal("YouTube".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<ContentItem>>("/api/content").await {
                    set_items.set(list);
                }
            });
        }
    });

    let add_item = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let plat = platform.get();
        api::spawn(async move {
            let body = CreateContentBody {
                title: t,
                platform: plat,
                status: Some("idea".into()),
            };
            match api::send_json::<_, ContentItem>("POST", "/api/content", &body).await {
                Ok(c) => {
                    set_items.update(|l| l.insert(0, c));
                    set_title.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let columns = [
        ("idea", "Ideas"),
        ("draft", "Drafts"),
        ("scheduled", "Scheduled"),
        ("published", "Published"),
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Studio"</div>
                <h1>"Content Planner"</h1>
            </div>
            <form class="yc-inline-form" on:submit=add_item>
                <input type="text" class="yc-input" placeholder="Capture an idea..." prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <select class="yc-select" on:change=move |ev| set_platform.set(event_target_value(&ev))>
                    <option>"YouTube"</option>
                    <option>"Instagram"</option>
                    <option>"TikTok"</option>
                    <option>"Blog"</option>
                    <option>"Newsletter"</option>
                    <option>"LinkedIn"</option>
                </select>
                <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
            </form>
        </header>

        <div class="yc-kanban">
            {columns.into_iter().map(|(status_key, heading)| view! {
                <div class="yc-kanban-col">
                    <div class="yc-row-between">
                        <span class="yc-eyebrow">{heading}</span>
                        <span class="yc-subtle yc-num">{move || items.get().iter().filter(|x| x.status.eq_ignore_ascii_case(status_key)).count()}</span>
                    </div>
                    <For
                        each={move || {
                            items
                                .get()
                                .into_iter()
                                .filter(|x| x.status.eq_ignore_ascii_case(status_key))
                                .collect::<Vec<_>>()
                        }}
                        key=|x| (x.id, x.status.clone())
                        let:item
                    >
                        <div class="yc-kanban-card">
                            <div class="yc-row-between">
                                <span class="yc-badge">{item.platform.clone()}</span>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let cid = item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/content/{cid}")).await.is_ok() {
                                            set_items.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                            <div style="font-weight:500;font-size:0.89rem">{item.title.clone()}</div>
                            <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                let cid = item.id;
                                let next = match item.status.as_str() {
                                    "idea" => "draft",
                                    "draft" => "scheduled",
                                    "scheduled" => "published",
                                    _ => "idea",
                                }.to_string();
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/content/{cid}"), &StatusBody { status: next.clone() }).await.is_ok() {
                                        set_items.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == cid) { x.status = next; } });
                                    }
                                });
                            }>
                                {match status_key {
                                    "idea" => "Move to Draft →",
                                    "draft" => "Schedule →",
                                    "scheduled" => "Publish →",
                                    _ => "Reopen",
                                }}
                            </button>
                        </div>
                    </For>
                </div>
            }).collect_view()}
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 7. VISION BOARD — Masonry Creative Canvas
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn VisionBoardPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (cards, set_cards) = signal(Vec::<VisionBoardItem>::new());
    let (composer_open, set_composer_open) = signal(false);
    let (title, set_title) = signal(String::new());
    let (note, set_note) = signal(String::new());
    let (img_url, set_img_url) = signal(String::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<VisionBoardItem>>("/api/vision-board").await {
                    set_cards.set(list);
                }
            });
        }
    });

    let add_card = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let n = note.get().trim().to_string();
        let raw_url = img_url.get().trim().to_string();
        let img = if raw_url.is_empty() {
            None
        } else {
            Some(raw_url)
        };
        api::spawn(async move {
            let body = CreateVisionBody {
                title: t,
                note: n,
                image_url: img,
            };
            match api::send_json::<_, VisionBoardItem>("POST", "/api/vision-board", &body).await {
                Ok(c) => {
                    set_cards.update(|l| l.insert(0, c));
                    set_title.set(String::new());
                    set_note.set(String::new());
                    set_img_url.set(String::new());
                    set_composer_open.set(false);
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Inspiration"</div>
                <h1>"Vision Board"</h1>
            </div>
            <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_composer_open.update(|o| *o = !*o)>
                {move || if composer_open.get() { "Close" } else { "+ Add card" }}
            </button>
        </header>

        <Show when=move || composer_open.get()>
            <Card>
                <form class="yc-stack" on:submit=add_card>
                    <input type="text" class="yc-input" placeholder="Title (e.g. Morning runs by the sea)" prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                    <textarea class="yc-textarea" rows="2" placeholder="Affirmation or why this matters..." prop:value=note on:input=move |ev| set_note.set(event_target_value(&ev))></textarea>
                    <input type="url" class="yc-input" placeholder="Optional https:// image URL" prop:value=img_url on:input=move |ev| set_img_url.set(event_target_value(&ev))/>
                    <div class="yc-row">
                        <button type="submit" class="yc-btn yc-btn-primary">"Pin to board"</button>
                    </div>
                </form>
            </Card>
        </Show>

        <Show
            when=move || !cards.get().is_empty()
            fallback=|| view! {
                <div class="yc-empty" style="padding:56px 24px">
                    <div class="yc-empty-title">"Your visual compass for 2027"</div>
                    "Pin affirmations, places, and images that remind you what you're building toward."
                </div>
            }
        >
            <div class="yc-masonry">
                <For each=move || cards.get() key=|c| c.id let:c>
                    <article class="yc-vision-card">
                        {if let Some(url) = c.image_url.clone().filter(|u| !u.is_empty()) {
                            view! { <img src=url alt=c.title.clone() class="yc-vision-img"/> }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                        <div class="yc-vision-body">
                            <div class="yc-row-between">
                                <h3>{c.title.clone()}</h3>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let cid = c.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/vision-board/{cid}")).await.is_ok() {
                                            set_cards.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                            {if !c.note.trim().is_empty() {
                                view! { <p class="yc-vision-quote">{format!("“{}”", c.note.trim())}</p> }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                        </div>
                    </article>
                </For>
            </div>
        </Show>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 8. YEAR IN DOTS — Annual Poster Grouped by Month
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn YearInDotsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let year = 2027;
    let (mood_map, set_mood_map) = signal(BTreeMap::<NaiveDate, MoodLevel>::new());
    let (selected_dot, set_selected_dot) = signal(Option::<(NaiveDate, Option<MoodLevel>)>::None);

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={year}")).await
                {
                    set_mood_map.set(list.into_iter().map(|m| (m.logged_on, m.mood)).collect());
                }
            });
        }
    });

    let month_names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Annual Reflection"</div>
                <h1>"Year in Dots · 2027"</h1>
            </div>
            <div class="yc-row">
                {MoodLevel::ALL.into_iter().map(|m| view! {
                    <span class="yc-row" style="gap:5px;font-size:0.78rem;color:var(--yc-ink-secondary)">
                        <span class="yc-mood-swatch" style=format!("--mood-color:{};width:10px;height:10px", m.color_hex())></span>
                        {m.label()}
                    </span>
                }).collect_view()}
            </div>
        </header>

        <Card>
            <div class="yc-year-poster">
                {move || {
                    let all_dots = build_year_dots(year, &mood_map.get());
                    (1..=12u32).map(|m| {
                        let m_dots: Vec<_> = all_dots.iter().filter(|d| d.date.month() == m).cloned().collect();
                        view! {
                            <div class="yc-month-row">
                                <span class="yc-month-label">{month_names[(m - 1) as usize]}</span>
                                <div class="yc-month-dots">
                                    {m_dots.into_iter().map(|dot| {
                                        let label = format!("{} — {}", dot.date.format("%d %b %Y"), dot.mood.map(|x| x.label()).unwrap_or("No entry"));
                                        let bg = dot.mood.map(|x| format!("background:{}", x.color_hex())).unwrap_or_default();
                                        let is_sel = selected_dot.get().map(|(sd, _)| sd == dot.date).unwrap_or(false);
                                        let cls = if is_sel { "yc-dot-cell active" } else { "yc-dot-cell" };
                                        view! {
                                            <button
                                                type="button"
                                                class=cls
                                                style=bg
                                                title=label.clone()
                                                aria-label=label
                                                on:click=move |_| set_selected_dot.set(Some((dot.date, dot.mood)))
                                            ></button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    }).collect_view()
                }}
            </div>
            <Show when=move || selected_dot.get().is_some()>
                <div class="yc-guest-bar yc-mt-3">
                    <span class="yc-num">
                        {move || {
                            if let Some((d, m)) = selected_dot.get() {
                                format!("{} — {}", d.format("%A, %d %B %Y"), m.map(|x| x.label()).unwrap_or("Unrecorded"))
                            } else {
                                String::new()
                            }
                        }}
                    </span>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| set_selected_dot.set(None)>"Clear"</button>
                </div>
            </Show>
        </Card>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 9. MONTHLY RESET — Distraction-Free Editorial Journal
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn MonthlyResetPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (month_key, set_month_key) = signal(today.format("%Y-%m").to_string());
    let (wins, set_wins) = signal(String::new());
    let (challenges, set_challenges) = signal(String::new());
    let (lessons, set_lessons) = signal(String::new());
    let (priorities, set_priorities) = signal(String::new());
    let (saved, set_saved) = signal(Vec::<MonthlyReset>::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<MonthlyReset>>("/api/monthly-resets").await {
                    set_saved.set(list);
                }
            });
        }
    });

    let save_reset = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let mk = month_key.get().trim().to_string();
        if yearcraft_shared::validation::validate_month_year(&mk).is_err() {
            auth.show_toast("Please choose a valid month.");
            return;
        }
        let body = UpsertMonthlyResetBody {
            month_year: mk,
            achievements: wins.get(),
            challenges: challenges.get(),
            lessons: lessons.get(),
            next_priorities: priorities.get(),
        };
        api::spawn(async move {
            match api::send_json::<_, MonthlyReset>("PUT", "/api/monthly-resets", &body).await {
                Ok(entry) => {
                    set_saved.update(|l| {
                        l.retain(|x| x.month_year != entry.month_year);
                        l.insert(0, entry);
                    });
                    auth.show_toast("Reflection saved.");
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <div class="yc-container yc-container-narrow" style="margin:0 auto">
            <header class="yc-page-head">
                <div>
                    <div class="yc-eyebrow">"Guided Reflection"</div>
                    <h1>"Monthly Reset"</h1>
                </div>
                <input type="month" class="yc-input" prop:value=month_key on:input=move |ev| set_month_key.set(event_target_value(&ev))/>
            </header>

            <Card>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"01"</span>
                    <h2 class="yc-mt-1">"What went well this month?"</h2>
                    <p class="yc-subtle">"Small wins count just as much as big milestones."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." prop:value=wins on:input=move |ev| set_wins.set(event_target_value(&ev))></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"02"</span>
                    <h2 class="yc-mt-1">"What felt heavy or challenging?"</h2>
                    <p class="yc-subtle">"Name the friction without judgment."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." prop:value=challenges on:input=move |ev| set_challenges.set(event_target_value(&ev))></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"03"</span>
                    <h2 class="yc-mt-1">"What are you taking forward?"</h2>
                    <p class="yc-subtle">"Lessons, habits, or reminders worth keeping."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." prop:value=lessons on:input=move |ev| set_lessons.set(event_target_value(&ev))></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"04"</span>
                    <h2 class="yc-mt-1">"Top priorities for next month"</h2>
                    <p class="yc-subtle">"Choose the three things that truly move the needle."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." prop:value=priorities on:input=move |ev| set_priorities.set(event_target_value(&ev))></textarea>
                </div>
                <div class="yc-row yc-mt-2">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=save_reset>"Save reflection"</button>
                </div>
            </Card>

            <Show when=move || !saved.get().is_empty()>
                <Card>
                    <h3>"Past Reflections"</h3>
                    <ul class="yc-list yc-mt-2">
                        <For each=move || saved.get() key=|e| e.month_year.clone() let:entry>
                            <li class="yc-task-row">
                                <div>
                                    <span class="yc-badge yc-num">{entry.month_year.clone()}</span>
                                    <div class="yc-muted yc-mt-1">{entry.achievements.clone()}</div>
                                </div>
                            </li>
                        </For>
                    </ul>
                </Card>
            </Show>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 10. SETTINGS — Sectioned Preferences & Curated Accent Swatches
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn SettingsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (sessions, set_sessions) = signal(Vec::<SessionInfo>::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<SessionInfo>>("/api/auth/sessions").await {
                    set_sessions.set(list);
                }
            });
        }
    });

    let save_prefs = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let body = UpdatePrefsBody {
            display_name: auth.display_name.get(),
            year_word: auth.year_word.get(),
            primary_color: auth.primary_color.get(),
            secondary_color: auth.secondary_color.get(),
            theme_mode: auth.theme_mode.get(),
            scene_preference: Some("auto".into()),
            reduced_motion: auth.reduced_motion.get(),
            onboarding_completed: Some(true),
        };
        api::spawn(async move {
            match api::send_json::<_, yearcraft_shared::UserPreferences>(
                "PUT",
                "/api/preferences",
                &body,
            )
            .await
            {
                Ok(prefs) => {
                    auth.apply_prefs(prefs);
                    auth.show_toast("Preferences saved.");
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let accents = [
        ("Forest Sage", "#2d5a43"),
        ("Terracotta", "#b4533c"),
        ("Slate Ink", "#2f4858"),
        ("Warm Plum", "#6b4c6a"),
        ("Amber Ochre", "#9a6b2f"),
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Workspace"</div>
                <h1>"Settings"</h1>
            </div>
            <button type="button" class="yc-btn yc-btn-primary" on:click=save_prefs>"Save changes"</button>
        </header>

        <div class="yc-settings-layout">
            <nav class="yc-settings-nav" aria-label="Settings sections">
                <a href="#profile">"Profile"</a>
                <a href="#appearance">"Appearance"</a>
                <a href="#security">"Security"</a>
            </nav>

            <div class="yc-stack" style="gap:20px">
                <Card>
                    <div id="profile">
                        <h2>"Profile"</h2>
                        <p class="yc-subtle yc-mt-1">"How YearCraft greets you each morning."</p>
                        <div class="yc-stack yc-mt-2" style="max-width:420px">
                            <label class="yc-eyebrow">"Display name"</label>
                            <input type="text" class="yc-input" placeholder="Your name" prop:value=move || auth.display_name.get() on:input=move |ev| auth.display_name.set(event_target_value(&ev))/>
                            <label class="yc-eyebrow yc-mt-1">"Personal word for 2027"</label>
                            <input type="text" class="yc-input" placeholder="e.g. Steady, Curious, Build" prop:value=move || auth.year_word.get() on:input=move |ev| auth.year_word.set(event_target_value(&ev))/>
                        </div>
                    </div>
                </Card>

                <Card>
                    <div id="appearance">
                        <h2>"Appearance & Accent"</h2>
                        <p class="yc-subtle yc-mt-1">"Warm paper light mode or calm obsidian dark mode."</p>
                        <div class="yc-row yc-mt-2">
                            <div class="yc-seg">
                                <button type="button" class=move || if auth.theme_mode.get() == "light" { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| auth.theme_mode.set("light".into())>"Light paper"</button>
                                <button type="button" class=move || if auth.theme_mode.get() == "dark" { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| auth.theme_mode.set("dark".into())>"Dark obsidian"</button>
                            </div>
                        </div>
                        <div class="yc-eyebrow yc-mt-3">"Accent color"</div>
                        <div class="yc-swatch-row yc-mt-1">
                            {accents.into_iter().map(|(label, hex)| view! {
                                <button
                                    type="button"
                                    class=move || if auth.primary_color.get().eq_ignore_ascii_case(hex) { "yc-swatch active" } else { "yc-swatch" }
                                    on:click=move |_| auth.primary_color.set(hex.to_string())
                                >
                                    <span class="yc-swatch-dot" style=format!("background:{hex}")></span>
                                    <span>{label}</span>
                                </button>
                            }).collect_view()}
                        </div>
                        <label class="yc-check-label yc-mt-3">
                            <input type="checkbox" class="yc-checkbox" prop:checked=move || auth.reduced_motion.get() on:change=move |_| auth.reduced_motion.update(|r| *r = !*r)/>
                            <span>"Reduce motion and transitions"</span>
                        </label>
                    </div>
                </Card>

                <Card>
                    <div id="security">
                        <h2>"Security & Active Sessions"</h2>
                        <p class="yc-subtle yc-mt-1">"Signed-in devices using your account."</p>
                        <div class="yc-mt-2">
                            <Show
                                when=move || !sessions.get().is_empty()
                                fallback=|| view! { <p class="yc-subtle">"Sign in to manage active sessions."</p> }
                            >
                                <ul class="yc-list">
                                    <For each=move || sessions.get() key=|s| s.id let:s>
                                        <li class="yc-task-row">
                                            <span class="yc-muted yc-ellipsis">
                                                {if s.is_current { "This browser (current)".to_string() } else { s.user_agent.clone().unwrap_or_else(|| "Signed-in browser".into()) }}
                                            </span>
                                            <Show when=move || !s.is_current>
                                                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                                    let sid = s.id;
                                                    api::spawn(async move {
                                                        if api::send_empty("DELETE", &format!("/api/auth/sessions/{sid}")).await.is_ok() {
                                                            set_sessions.update(|l| l.retain(|x| x.id != sid));
                                                        }
                                                    });
                                                }>"Revoke"</button>
                                            </Show>
                                        </li>
                                    </For>
                                </ul>
                            </Show>
                        </div>
                    </div>
                </Card>
            </div>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// DEDICATED ROUTE: /goals/:id — Individual Goal Detail Page
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn GoalDetailPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let params = leptos_router::hooks::use_params_map();
    let goal_id_str = move || params.read().get("id").unwrap_or_default();
    let (goal, set_goal) = signal(Option::<GoalItem>::None);
    let (loaded, set_loaded) = signal(false);

    Effect::new(move |_| {
        let id_text = goal_id_str();
        if auth.user_id.get().is_some() && !id_text.is_empty() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    let found = list.into_iter().find(|g| g.id.to_string() == id_text);
                    set_goal.set(found);
                }
                set_loaded.set(true);
            });
        } else {
            set_goal.set(None);
            set_loaded.set(true);
        }
    });

    view! {
        <div class="yc-container yc-container-narrow" style="margin:0 auto">
            <header class="yc-page-head">
                <div>
                    <div class="yc-eyebrow">"Goal Detail"</div>
                    <h1>{move || goal.get().map(|g| g.title).unwrap_or_else(|| "Goal".to_string())}</h1>
                </div>
                <a href="/goals" class="yc-btn yc-btn-sm">"← All goals"</a>
            </header>

            <Show
                when=move || goal.get().is_some()
                fallback=move || view! {
                    <div class="yc-empty">
                        <div class="yc-empty-title">
                            {move || if !loaded.get() { "Loading goal..." } else if auth.user_id.get().is_none() { "Sign in to view your goal" } else { "Goal not found" }}
                        </div>
                        <a href="/goals" class="yc-btn yc-btn-sm yc-mt-2">"Back to Goals"</a>
                    </div>
                }
            >
                {move || {
                    let g = goal.get()?;
                    let gid = g.id;
                    let prog = Signal::derive(move || goal.get().map(|x| x.progress.clamp(0, 100) as u8).unwrap_or(0));
                    Some(view! {
                        <Card>
                            <div class="yc-row-between">
                                <span class="yc-badge">{g.category.clone()}</span>
                                <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% complete", prog.get())}</span>
                            </div>
                            <div class="yc-mt-2">
                                <MountainJourney progress=prog/>
                            </div>
                            <div class="yc-progress-track yc-mt-3">
                                <div class="yc-progress-fill" style=move || format!("width:{}%", prog.get())></div>
                            </div>
                            <div class="yc-row yc-mt-3">
                                <button type="button" class="yc-btn" on:click=move |_| {
                                    let next = (prog.get() as i16 - 10).max(0);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goal.update(|opt| { if let Some(x) = opt { x.progress = next; } });
                                        }
                                    });
                                }>"−10%"</button>
                                <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| {
                                    let next = (prog.get() as i16 + 10).min(100);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goal.update(|opt| { if let Some(x) = opt { x.progress = next; } });
                                        }
                                    });
                                }>"+10%"</button>
                                <button type="button" class="yc-btn yc-btn-ghost" on:click=move |_| {
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/goals/{gid}")).await.is_ok() {
                                            set_goal.set(None);
                                            auth.show_toast("Goal deleted.");
                                        }
                                    });
                                }>"Delete goal"</button>
                            </div>
                        </Card>
                    })
                }}
            </Show>
        </div>
    }
}

#[derive(Deserialize)]
struct AuthMePayload {
    user_id: Uuid,
    preferences: yearcraft_shared::UserPreferences,
}

#[derive(Deserialize)]
struct AuthDone {
    #[allow(dead_code)]
    user_id: Option<Uuid>,
}

fn oauth_buttons(
    set_err: WriteSignal<Option<String>>,
    action_label: &'static str,
) -> impl IntoView {
    let start_oauth = move |provider: &'static str| {
        set_err.set(None);
        api::spawn(async move {
            match api::get_json::<serde_json::Value>(&format!("/api/auth/oauth/{provider}")).await {
                Ok(_) => {}
                Err(msg) => set_err.set(Some(msg)),
            }
        });
    };

    view! {
        <div class="yc-stack" style="gap:8px">
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("google")>
                <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
                    <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
                    <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
                    <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l3.66-2.84z"/>
                    <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/>
                </svg>
                <span>{format!("{action_label} with Google (Gmail)")}</span>
            </button>
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("github")>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0 1 12 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0 0 22 12.017C22 6.484 17.522 2 12 2z"/>
                </svg>
                <span>{format!("{action_label} with GitHub")}</span>
            </button>
            <button type="button" class="yc-btn yc-btn-full yc-oauth-btn" on:click=move |_| start_oauth("apple")>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M18.71 19.5c-.83 1.24-1.71 2.45-3.05 2.47-1.34.03-1.77-.79-3.29-.79-1.53 0-2 .77-3.27.82-1.31.05-2.3-1.32-3.14-2.53C4.25 17 2.94 12.45 4.7 9.39c.87-1.52 2.43-2.48 4.12-2.51 1.28-.02 2.5.87 3.29.87.78 0 2.26-1.07 3.81-.91.65.03 2.47.26 3.64 1.98-.09.06-2.17 1.28-2.15 3.81.03 3.02 2.65 4.03 2.68 4.04-.03.07-.42 1.44-1.38 2.83M15.97 6.33c.64-.78 1.08-1.86.96-2.94-.93.04-2.06.62-2.72 1.4-.58.68-1.1 1.79-.96 2.84 1.04.08 2.08-.52 2.72-1.3z"/>
                </svg>
                <span>{format!("{action_label} with Apple")}</span>
            </button>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// DEDICATED ROUTE: /signin
// ─────────────────────────────────────────────────────────────────────────────
#[component]
pub fn SignInPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = leptos_router::hooks::use_navigate();
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (submitting, set_submitting) = signal(false);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);
        let em = email.get().trim().to_string();
        let pw = password.get();
        if em.is_empty() || pw.is_empty() {
            set_error_msg.set(Some("Please enter your email and password.".into()));
            return;
        }
        set_submitting.set(true);
        let nav = navigate.clone();
        api::spawn(async move {
            let body = yearcraft_shared::LoginRequest {
                email: em,
                password: pw,
            };
            match api::send_json::<_, AuthDone>("POST", "/api/auth/login", &body).await {
                Ok(_) => {
                    if let Ok(me) = api::get_json::<AuthMePayload>("/api/auth/me").await {
                        let uid = me.user_id;
                        auth.user_id.set(Some(uid));
                        auth.apply_prefs(me.preferences);
                        auth.show_toast("Welcome back to YearCraft.");
                        nav(&format!("/u/{uid}/today"), Default::default());
                    } else {
                        nav("/", Default::default());
                    }
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_submitting.set(false);
        });
    };

    view! {
        <div class="yc-auth-page">
            <Card>
                <div class="yc-eyebrow">"Welcome back"</div>
                <h1 class="yc-mt-1">"Sign in to YearCraft"</h1>
                <p class="yc-muted yc-mt-1">"Access your private workspace across every device."</p>
                <div class="yc-mt-3">
                    {oauth_buttons(set_error_msg, "Continue")}
                </div>
                <div class="yc-divider"><span>"or continue with email"</span></div>
                <form class="yc-stack" on:submit=on_submit>
                    <input type="email" class="yc-input" placeholder="Email or Gmail address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                    <input type="password" class="yc-input" placeholder="Password" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                    <Show when=move || error_msg.get().is_some()>
                        <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                    </Show>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                        {move || if submitting.get() { "Signing in..." } else { "Sign in" }}
                    </button>
                </form>
                <p class="yc-subtle yc-mt-3" style="text-align:center">
                    "New to YearCraft? "
                    <a href="/signup" style="color:var(--yc-accent);font-weight:600;text-decoration:none">"Create an account"</a>
                </p>
            </Card>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// DEDICATED ROUTE: /signup
// ─────────────────────────────────────────────────────────────────────────────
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
                        auth.apply_prefs(me.preferences);
                        auth.show_toast("Your personal workspace is ready.");
                        nav(&format!("/u/{uid}/today"), Default::default());
                    } else {
                        nav("/", Default::default());
                    }
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_submitting.set(false);
        });
    };

    view! {
        <div class="yc-auth-page">
            <Card>
                <div class="yc-eyebrow">"Start your 2027"</div>
                <h1 class="yc-mt-1">"Create your account"</h1>
                <p class="yc-muted yc-mt-1">"Sign up with Gmail, GitHub, Apple, or any email address."</p>
                <div class="yc-mt-3">
                    {oauth_buttons(set_error_msg, "Sign up")}
                </div>
                <div class="yc-divider"><span>"or register with email"</span></div>
                <form class="yc-stack" on:submit=on_submit>
                    <input type="text" class="yc-input" placeholder="Your name" prop:value=display_name on:input=move |ev| set_display_name.set(event_target_value(&ev))/>
                    <input type="email" class="yc-input" placeholder="Email or Gmail address" required prop:value=email on:input=move |ev| set_email.set(event_target_value(&ev))/>
                    <input type="password" class="yc-input" placeholder="Password (10+ characters)" required prop:value=password on:input=move |ev| set_password.set(event_target_value(&ev))/>
                    <Show when=move || error_msg.get().is_some()>
                        <div class="yc-error-box" role="alert">{move || error_msg.get().unwrap_or_default()}</div>
                    </Show>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-full" disabled=submitting>
                        {move || if submitting.get() { "Creating account..." } else { "Create account" }}
                    </button>
                </form>
                <p class="yc-subtle yc-mt-3" style="text-align:center">
                    "Already have an account? "
                    <a href="/signin" style="color:var(--yc-accent);font-weight:600;text-decoration:none">"Sign in"</a>
                </p>
            </Card>
        </div>
    }
}

// ─────────────────────────────────────────────────────────────────────────────
