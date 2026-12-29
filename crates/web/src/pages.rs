//! Interactive Year Craft module pages connected directly to Neon PostgreSQL via `/api/*`.
//! No fabricated personal data is pre-populated; new workspaces start completely clean.

use crate::{api, components::GlassCard, AuthState};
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

/// Interactive SVG mountain-climbing progression driven by real progress (0..=100).
#[component]
pub fn MountainSvg(progress: Signal<u8>) -> impl IntoView {
    let climber_pos = move || {
        let p = progress.get().min(100) as f32 / 100.0;
        let x = 96.0 + p * 304.0;
        let y = 152.0 - p * 108.0;
        (x, y)
    };

    view! {
        <svg
            class="yc-mountain"
            viewBox="0 0 800 180"
            width="100%"
            height="170"
            preserveAspectRatio="xMidYMax slice"
            style="width:100%;height:170px;display:block;border-radius:16px;"
            role="img"
            aria-label="Mountain climbing goal progression"
        >
            <defs>
                <linearGradient id="ycSky" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#dbeafe" stop-opacity="0.72"/>
                    <stop offset="55%" stop-color="#ede9fe" stop-opacity="0.65"/>
                    <stop offset="100%" stop-color="#fce7f3" stop-opacity="0.60"/>
                </linearGradient>
                <linearGradient id="ycFarPeak" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#c4b5fd" stop-opacity="0.75"/>
                    <stop offset="100%" stop-color="#818cf8" stop-opacity="0.30"/>
                </linearGradient>
                <linearGradient id="ycMainPeak" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#a5b4fc" stop-opacity="0.95"/>
                    <stop offset="100%" stop-color="#6366f1" stop-opacity="0.45"/>
                </linearGradient>
                <linearGradient id="ycSnow" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#ffffff" stop-opacity="0.96"/>
                    <stop offset="100%" stop-color="#e0e7ff" stop-opacity="0.72"/>
                </linearGradient>
                <linearGradient id="ycMeadow" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#ffffff" stop-opacity="0.55"/>
                    <stop offset="100%" stop-color="#c7d2fe" stop-opacity="0.40"/>
                </linearGradient>
            </defs>
            <rect width="800" height="180" fill="url(#ycSky)"/>
            <circle cx="655" cy="54" r="30" fill="#fef3c7" fill-opacity="0.75"/>
            <circle cx="655" cy="54" r="46" fill="#fef3c7" fill-opacity="0.25"/>
            <ellipse cx="155" cy="48" rx="42" ry="12" fill="#ffffff" fill-opacity="0.62"/>
            <ellipse cx="180" cy="42" rx="28" ry="10" fill="#ffffff" fill-opacity="0.58"/>
            <ellipse cx="520" cy="40" rx="48" ry="13" fill="#ffffff" fill-opacity="0.55"/>
            <polygon points="0,180 120,104 235,126 365,68 485,112 610,74 730,118 800,98 800,180" fill="url(#ycFarPeak)"/>
            <polygon points="40,180 400,42 745,180" fill="url(#ycMainPeak)"/>
            <polygon points="400,42 745,180 455,180" fill="#4f46e5" fill-opacity="0.16"/>
            <polygon points="348,62 400,42 456,64 426,72 400,60 374,73" fill="url(#ycSnow)"/>
            <path d="M0,158 Q180,136 360,156 T800,148 L800,180 L0,180 Z" fill="url(#ycMeadow)"/>
            <path d="M96,152 Q210,130 280,102 T400,44" fill="none" stroke="#ffffff" stroke-width="2.5" stroke-dasharray="5 6" stroke-linecap="round" stroke-opacity="0.88"/>
            <line x1="400" y1="42" x2="400" y2="20" stroke="#4f46e5" stroke-width="2"/>
            <polygon points="400,20 422,26 400,33" fill="#10b981"/>
            <polygon points="615,152 623,128 631,152" fill="#4f46e5" fill-opacity="0.28"/>
            <polygon points="632,155 639,136 646,155" fill="#4f46e5" fill-opacity="0.22"/>
            <polygon points="56,156 64,132 72,156" fill="#4f46e5" fill-opacity="0.24"/>
            <g>
                <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="14" fill="#6366f1" fill-opacity="0.22"/>
                <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="8" fill="#6366f1" stroke="#ffffff" stroke-width="3"/>
            </g>
        </svg>
    }
}

#[component]
pub fn TodayPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let today_label = today.format("%A, %d %B %Y").to_string();

    let (tasks, set_tasks) = signal(Vec::<TaskItem>::new());
    let (task_input, set_task_input) = signal(String::new());
    let (habits, set_habits) = signal(Vec::<HabitItem>::new());
    let (habit_input, set_habit_input) = signal(String::new());
    let (habit_filter, set_habit_filter) = signal("all");
    let (selected_mood, set_selected_mood) = signal(Option::<MoodLevel>::None);
    let (water, set_water) = signal(0i16);
    let (journal, set_journal) = signal(String::new());
    let (saving_journal, set_saving_journal) = signal(false);

    // Load real user data from Neon PostgreSQL when authenticated.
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
                Ok(task) => {
                    set_tasks.update(|l| l.insert(0, task));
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
                auth.show_toast(format!("Mood saved: {}", m.label()));
            }
        });
    };

    let save_water = move |new_val: i16| {
        let v = new_val.clamp(0, 8);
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
            if let Err(e) = api::send_json::<_, HealthLog>("PUT", "/api/health-logs", &body).await {
                auth.show_toast(e);
            }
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
                Ok(_) => auth.show_toast("Journal entry saved to Neon PostgreSQL."),
                Err(e) => auth.show_toast(e),
            }
            set_saving_journal.set(false);
        });
    };

    view! {
        <GlassCard class="yc-hero">
            <div class="yc-hero-top">
                <div>
                    <div class="yc-eyebrow">{today_label}</div>
                    <h1>{move || {
                        let name = auth.display_name.get();
                        if name.trim().is_empty() {
                            "Welcome to your day".to_string()
                        } else {
                            format!("Welcome back, {}", name.trim())
                        }
                    }}</h1>
                    <p class="yc-muted">"Set your intentions, tick your habits, and keep moving steadily."</p>
                </div>
                <div class="yc-hero-stat">
                    <span class="yc-doto yc-big-num">{move || format!("{}%", habit_pct())}</span>
                    <span class="yc-muted">{move || format!("{}/{} habits", done_habits(), total_habits())}</span>
                </div>
            </div>
            <MountainSvg progress=Signal::derive(habit_pct)/>
        </GlassCard>

        <div class="yc-grid-2">
            <GlassCard>
                <div class="yc-card-header">
                    <h2>"Daily Tasks"</h2>
                    <span class="yc-muted">{move || format!("{}", tasks.get().len())}</span>
                </div>
                <form class="yc-inline-form" on:submit=add_task>
                    <input
                        type="text"
                        class="yc-input"
                        placeholder="Add a task for today..."
                        prop:value=task_input
                        on:input=move |ev| set_task_input.set(event_target_value(&ev))
                    />
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <Show
                    when=move || !tasks.get().is_empty()
                    fallback=move || view! {
                        <p class="yc-empty">{move || if auth.user_id.get().is_none() { "Sign in to save your daily tasks." } else { "No tasks yet. Add your first focus item above." }}</p>
                    }
                >
                    <ul class="yc-list">
                        <For each=move || tasks.get() key=|t| (t.id, t.completed) let:task>
                            <li class="yc-list-item">
                                <label class="yc-check-row">
                                    <input
                                        type="checkbox"
                                        prop:checked=task.completed
                                        on:change=move |_| {
                                            let next = !task.completed;
                                            let tid = task.id;
                                            api::spawn(async move {
                                                match api::send_json::<_, TaskItem>(
                                                    "PATCH",
                                                    &format!("/api/tasks/{tid}"),
                                                    &ToggleCompletedBody { completed: next },
                                                ).await {
                                                    Ok(updated) => {
                                                        set_tasks.update(|l| {
                                                            if let Some(x) = l.iter_mut().find(|i| i.id == tid) {
                                                                *x = updated;
                                                            }
                                                        });
                                                    }
                                                    Err(e) => auth.show_toast(e),
                                                }
                                            });
                                        }
                                    />
                                    <span class=if task.completed { "yc-done" } else { "" }>{task.title.clone()}</span>
                                </label>
                                <button
                                    type="button"
                                    class="yc-icon-btn"
                                    aria-label="Delete task"
                                    on:click=move |_| {
                                        let tid = task.id;
                                        api::spawn(async move {
                                            match api::send_empty("DELETE", &format!("/api/tasks/{tid}")).await {
                                                Ok(_) => set_tasks.update(|l| l.retain(|x| x.id != tid)),
                                                Err(e) => auth.show_toast(e),
                                            }
                                        });
                                    }
                                >"×"</button>
                            </li>
                        </For>
                    </ul>
                </Show>
            </GlassCard>

            <GlassCard>
                <div class="yc-card-header">
                    <h2>"Today's Habits"</h2>
                    <div class="yc-tabs" role="tablist">
                        <button type="button" class=move || if habit_filter.get() == "all" { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_habit_filter.set("all")>"All"</button>
                        <button type="button" class=move || if habit_filter.get() == "todo" { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_habit_filter.set("todo")>"To do"</button>
                        <button type="button" class=move || if habit_filter.get() == "done" { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_habit_filter.set("done")>"Done"</button>
                    </div>
                </div>
                <form class="yc-inline-form" on:submit=add_habit>
                    <input
                        type="text"
                        class="yc-input"
                        placeholder="Add a daily habit..."
                        prop:value=habit_input
                        on:input=move |ev| set_habit_input.set(event_target_value(&ev))
                    />
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <Show
                    when=move || !habits.get().is_empty()
                    fallback=move || view! {
                        <p class="yc-empty">{move || if auth.user_id.get().is_none() { "Sign in to track daily habits and streaks." } else { "No habits tracked yet. Add your core daily habits." }}</p>
                    }
                >
                    <ul class="yc-list">
                        <For
                            each=move || {
                                let filter = habit_filter.get();
                                habits.get().into_iter().filter(|h| match filter {
                                    "todo" => !h.completed_today,
                                    "done" => h.completed_today,
                                    _ => true,
                                }).collect::<Vec<_>>()
                            }
                            key=|h| (h.id, h.completed_today, h.current_streak)
                            let:habit
                        >
                            <li class="yc-list-item">
                                <label class="yc-check-row">
                                    <input
                                        type="checkbox"
                                        prop:checked=habit.completed_today
                                        on:change=move |_| {
                                            let hid = habit.id;
                                            let next = !habit.completed_today;
                                            api::spawn(async move {
                                                let body = ToggleHabitRequest { logged_on: today, completed: next };
                                                match api::send_json::<_, serde_json::Value>("PUT", &format!("/api/habits/{hid}/toggle"), &body).await {
                                                    Ok(_) => {
                                                        if let Ok(list) = api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await {
                                                            set_habits.set(list);
                                                        }
                                                    }
                                                    Err(e) => auth.show_toast(e),
                                                }
                                            });
                                        }
                                    />
                                    <span class=if habit.completed_today { "yc-done" } else { "" }>{habit.name.clone()}</span>
                                </label>
                                <div class="yc-check-row">
                                    <span class="yc-muted">{format!("{}d", habit.current_streak)}</span>
                                    <button
                                        type="button"
                                        class="yc-icon-btn"
                                        aria-label="Delete habit"
                                        on:click=move |_| {
                                            let hid = habit.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/habits/{hid}")).await.is_ok() {
                                                    set_habits.update(|l| l.retain(|x| x.id != hid));
                                                }
                                            });
                                        }
                                    >"×"</button>
                                </div>
                            </li>
                        </For>
                    </ul>
                </Show>
            </GlassCard>
        </div>

        <div class="yc-grid-3">
            <GlassCard>
                <h2>"Mood"</h2>
                <p class="yc-muted">"How are you feeling today?"</p>
                <div class="yc-mood-row">
                    {MoodLevel::ALL.into_iter().map(|m| {
                        view! {
                            <button
                                type="button"
                                class=move || if selected_mood.get() == Some(m) { "yc-mood-btn active" } else { "yc-mood-btn" }
                                style=format!("--mood-color: {}", m.color_hex())
                                on:click=move |_| set_mood(m)
                            >
                                <span class="yc-mood-dot"></span>
                                <span>{m.label()}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            </GlassCard>

            <GlassCard>
                <div class="yc-card-header">
                    <h2>"Water"</h2>
                    <span class="yc-doto yc-big-num-sm">{move || format!("{}/8", water.get())}</span>
                </div>
                <p class="yc-muted">"Tap to fill a glass (persists per day)."</p>
                <div class="yc-water-bar" role="progressbar" aria-valuemin="0" aria-valuemax="8" aria-valuenow=move || water.get()>
                    <div class="yc-water-fill" style=move || format!("width: {}%", (water.get() as u16 * 100) / 8)></div>
                </div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| save_water(water.get() + 1)>"+1 glass"</button>
                    <button type="button" class="yc-btn" on:click=move |_| save_water(0)>"Reset"</button>
                </div>
            </GlassCard>

            <GlassCard>
                <div class="yc-card-header">
                    <h2>"Quick Journal"</h2>
                    <button type="button" class="yc-btn yc-btn-primary yc-btn-sm" disabled=saving_journal on:click=save_journal>
                        {move || if saving_journal.get() { "Saving..." } else { "Save" }}
                    </button>
                </div>
                <textarea
                    class="yc-textarea"
                    rows="4"
                    placeholder="Capture a thought, win, or reflection..."
                    prop:value=journal
                    on:input=move |ev| set_journal.set(event_target_value(&ev))
                ></textarea>
            </GlassCard>
        </div>
    }
}

#[component]
pub fn GoalsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (goals, set_goals) = signal(Vec::<GoalItem>::new());
    let (title, set_title) = signal(String::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    set_goals.set(list);
                }
            });
        } else {
            set_goals.set(Vec::new());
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
        api::spawn(async move {
            let body = CreateGoalRequest {
                title: t,
                description: None,
                category: Some("Personal".into()),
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
        <GlassCard>
            <div class="yc-hero-top">
                <div>
                    <h1>"Goals"</h1>
                    <p class="yc-muted">"Every step moves you closer to the summit."</p>
                </div>
                <div class="yc-hero-stat">
                    <span class="yc-doto yc-big-num">{move || format!("{}%", overall.get())}</span>
                    <span class="yc-muted">"overall progress"</span>
                </div>
            </div>
            <MountainSvg progress=overall/>
        </GlassCard>

        <GlassCard>
            <form class="yc-inline-form" on:submit=add_goal>
                <input
                    type="text"
                    class="yc-input"
                    placeholder="Add a 2027 goal..."
                    prop:value=title
                    on:input=move |ev| set_title.set(event_target_value(&ev))
                />
                <button type="submit" class="yc-btn yc-btn-primary">"Add Goal"</button>
            </form>
            <Show
                when=move || !goals.get().is_empty()
                fallback=move || view! {
                    <p class="yc-empty">{move || if auth.user_id.get().is_none() { "Sign in to create and track your 2027 goals." } else { "No goals added yet. Start with your top 3 priorities for 2027." }}</p>
                }
            >
                <div class="yc-grid-3">
                    <For each=move || goals.get() key=|g| (g.id, g.progress) let:goal>
                        <div class="yc-subcard">
                            <div class="yc-card-header">
                                <h3>{goal.title.clone()}</h3>
                                <span class="yc-doto">{format!("{}%", goal.progress)}</span>
                            </div>
                            <div class="yc-muted">{goal.category.clone()}</div>
                            <div class="yc-water-bar">
                                <div class="yc-water-fill" style=format!("width: {}%", goal.progress)></div>
                            </div>
                            <div class="yc-btn-row">
                                <button type="button" class="yc-btn" on:click=move |_| {
                                    let gid = goal.id;
                                    let next = (goal.progress - 10).max(0);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                        }
                                    });
                                }>"-10%"</button>
                                <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| {
                                    let gid = goal.id;
                                    let next = (goal.progress + 10).min(100);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                        }
                                    });
                                }>"+10%"</button>
                                <button type="button" class="yc-icon-btn" aria-label="Delete goal" on:click=move |_| {
                                    let gid = goal.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/goals/{gid}")).await.is_ok() {
                                            set_goals.update(|l| l.retain(|x| x.id != gid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </div>
                    </For>
                </div>
            </Show>
        </GlassCard>
    }
}

#[component]
pub fn FinancesPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (txs, set_txs) = signal(Vec::<FinancialTransaction>::new());
    let (category, set_category) = signal(String::new());
    let (amount_str, set_amount_str) = signal(String::new());
    let (is_income, set_is_income) = signal(true);
    let (target_str, set_target_str) = signal("1000.00".to_string());
    let (currency, set_currency) = signal("USD".to_string());

    let currency_symbol = move || {
        CURRENCIES
            .iter()
            .find(|(c, _, _, _)| c.eq_ignore_ascii_case(&currency.get()))
            .map(|(_, sym, _, _)| sym.trim().to_string())
            .unwrap_or_else(|| "$".to_string())
    };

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
        } else {
            set_txs.set(Vec::new());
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

    let fill_pct = move || {
        let target = Decimal::from_str_exact(target_str.get().trim()).unwrap_or(Decimal::ZERO);
        let (_, _, net) = totals();
        savings_fill_percent(net, target)
    };

    let add_tx = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let Ok(amt) = Decimal::from_str_exact(amount_str.get().trim()) else {
            auth.show_toast("Enter a valid numeric amount (e.g. 42.50).");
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
            auth.show_toast("Enter a valid savings target.");
            return;
        };
        api::spawn(async move {
            let body = UpsertSavingsBody {
                title: Some("2027 Savings Goal".into()),
                target_amount: target.round_dp(2),
            };
            match api::send_json::<_, SavingsGoal>("PUT", "/api/finances/savings-goals", &body)
                .await
            {
                Ok(_) => auth.show_toast("Savings goal saved."),
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <div class="yc-grid-2">
            <GlassCard>
                <div class="yc-card-header">
                    <div>
                        <h1>"Finances"</h1>
                        <p class="yc-muted">"Exact decimal tracking — zero floating-point drift."</p>
                    </div>
                    <select
                        class="yc-input"
                        style="max-width:210px;flex:0 0 auto"
                        aria-label="Select currency"
                        prop:value=currency
                        on:change=move |ev| set_currency.set(event_target_value(&ev))
                    >
                        {CURRENCIES.into_iter().map(|(code, _sym, label, _dp)| view! {
                            <option value=code>{label}</option>
                        }).collect_view()}
                    </select>
                </div>
                <div class="yc-grid-3 yc-spacer-top">
                    <div class="yc-subcard"><span class="yc-muted">"Income"</span><div class="yc-doto yc-big-num-sm">{move || format_money(totals().0, &currency.get())}</div></div>
                    <div class="yc-subcard"><span class="yc-muted">"Expenses"</span><div class="yc-doto yc-big-num-sm">{move || format_money(totals().1, &currency.get())}</div></div>
                    <div class="yc-subcard"><span class="yc-muted">"Net"</span><div class="yc-doto yc-big-num-sm">{move || format_money(totals().2, &currency.get())}</div></div>
                </div>
                <form class="yc-inline-form yc-spacer-top" on:submit=add_tx>
                    <input type="text" class="yc-input" placeholder="Category" prop:value=category on:input=move |ev| set_category.set(event_target_value(&ev))/>
                    <input type="text" class="yc-input" placeholder="Amount (e.g. 42.50)" prop:value=amount_str on:input=move |ev| set_amount_str.set(event_target_value(&ev))/>
                    <select class="yc-input" on:change=move |ev| set_is_income.set(event_target_value(&ev) == "income")>
                        <option value="income">"Income"</option>
                        <option value="expense">"Expense"</option>
                    </select>
                    <button type="submit" class="yc-btn yc-btn-primary">"Record"</button>
                </form>
                <Show when=move || !txs.get().is_empty()>
                    <ul class="yc-list yc-spacer-top">
                        <For each=move || txs.get() key=|tx| tx.id let:tx>
                            <li class="yc-list-item">
                                <span>{tx.category.clone()}</span>
                                <div class="yc-check-row">
                                    <span class="yc-doto">{move || {
                                        let formatted = format_money(tx.amount, &currency.get());
                                        if tx.is_income { format!("+{formatted}") } else { format!("-{formatted}") }
                                    }}</span>
                                    <button
                                        type="button"
                                        class="yc-icon-btn"
                                        aria-label="Delete transaction"
                                        on:click=move |_| {
                                            let tid = tx.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/finances/transactions/{tid}")).await.is_ok() {
                                                    set_txs.update(|l| l.retain(|x| x.id != tid));
                                                }
                                            });
                                        }
                                    >"×"</button>
                                </div>
                            </li>
                        </For>
                    </ul>
                </Show>
            </GlassCard>

            <GlassCard>
                <h2>"Savings Jar"</h2>
                <div class="yc-inline-form">
                    <label class="yc-muted">{move || format!("Goal ({}):", currency_symbol())}</label>
                    <input type="text" class="yc-input" prop:value=target_str on:input=move |ev| set_target_str.set(event_target_value(&ev))/>
                    <button type="button" class="yc-btn yc-btn-primary" on:click=save_target>"Save"</button>
                </div>
                <div class="yc-jar-wrap">
                    <div class="yc-jar">
                        <div class="yc-jar-fill" style=move || format!("height: {}%", fill_pct())></div>
                    </div>
                    <div class="yc-doto yc-big-num">{move || format!("{}%", fill_pct())}</div>
                </div>
            </GlassCard>
        </div>
    }
}

#[component]
pub fn YearInDotsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let year = 2027;
    let (mood_map, set_mood_map) = signal(BTreeMap::<NaiveDate, MoodLevel>::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={year}")).await
                {
                    let map = list.into_iter().map(|m| (m.logged_on, m.mood)).collect();
                    set_mood_map.set(map);
                }
            });
        } else {
            set_mood_map.set(BTreeMap::new());
        }
    });

    view! {
        <GlassCard>
            <div class="yc-card-header">
                <div>
                    <h1>"Year in Dots — 2027"</h1>
                    <p class="yc-muted">"One dot for every day of the year. Unrecorded days stay neutral."</p>
                </div>
                <span class="yc-doto yc-big-num-sm">"365 days"</span>
            </div>
            <div class="yc-mood-row yc-spacer-bottom">
                {MoodLevel::ALL.into_iter().map(|m| view! {
                    <span class="yc-legend-item">
                        <span class="yc-dot-sample" style=format!("background: {}", m.color_hex())></span>
                        {m.label()}
                    </span>
                }).collect_view()}
                <span class="yc-legend-item"><span class="yc-dot-sample neutral"></span>"Unrecorded"</span>
            </div>
            <div class="yc-dots-grid" role="grid" aria-label="2027 daily mood dots">
                {move || {
                    let dots = build_year_dots(year, &mood_map.get());
                    dots.into_iter().map(|dot| {
                        let label = format!("{} — {}", dot.date.format("%b %d, %Y"), dot.mood.map(|m| m.label()).unwrap_or("Unrecorded"));
                        let bg = dot.mood.map(|m| m.color_hex()).unwrap_or("rgba(100,116,139,0.22)");
                        view! {
                            <span class="yc-year-dot" title=label.clone() aria-label=label style=format!("background: {}", bg)></span>
                        }
                    }).collect_view()
                }}
            </div>
        </GlassCard>
    }
}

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

    let prev_month = move |_| {
        if month.get() == 1 {
            set_month.set(12);
            set_year.update(|y| *y -= 1);
        } else {
            set_month.update(|m| *m -= 1);
        }
    };

    let next_month = move |_| {
        if month.get() == 12 {
            set_month.set(1);
            set_year.update(|y| *y += 1);
        } else {
            set_month.update(|m| *m += 1);
        }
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

    let weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

    view! {
        <div class="yc-grid-2">
            <GlassCard>
                <div class="yc-card-header">
                    <h1>{month_label}</h1>
                    <div class="yc-btn-row" style="margin-top:0">
                        <button type="button" class="yc-btn" on:click=prev_month>"‹ Prev"</button>
                        <button type="button" class="yc-btn" on:click=next_month>"Next ›"</button>
                    </div>
                </div>
                <div class="yc-cal-grid yc-spacer-top">
                    {weekdays.into_iter().map(|wd| view! {
                        <div class="yc-eyebrow" style="text-align:center">{wd}</div>
                    }).collect_view()}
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
                                let cls = if is_sel || is_today { "yc-cal-cell today" } else { "yc-cal-cell" };
                                view! {
                                    <button type="button" class=cls style="cursor:pointer;text-align:left;" on:click=move |_| set_selected_day.set(d)>
                                        <span class="yc-doto">{d}</span>
                                        {if has_ev { view! { <span class="yc-dot-sample" style="--mood-color:#6366f1;background:#6366f1"></span> }.into_any() } else { view! { <span></span> }.into_any() }}
                                    </button>
                                }.into_any()
                            }
                        }).collect_view()
                    }}
                </div>
            </GlassCard>

            <GlassCard>
                <h2>{move || selected_date().format("%A, %d %B %Y").to_string()}</h2>
                <p class="yc-muted">"Add plans, reminders, or deadlines for this date."</p>
                <form class="yc-inline-form" on:submit=add_event>
                    <input type="text" class="yc-input" placeholder="Add an event or plan..." prop:value=event_input on:input=move |ev| set_event_input.set(event_target_value(&ev))/>
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <ul class="yc-list">
                    <For
                        each=move || {
                            let target = selected_date();
                            events.get().into_iter().filter(|ev| ev.event_date == target).collect::<Vec<_>>()
                        }
                        key=|ev| ev.id
                        let:ev_item
                    >
                        <li class="yc-list-item">
                            <span>{ev_item.title.clone()}</span>
                            <button
                                type="button"
                                class="yc-icon-btn"
                                aria-label="Delete event"
                                on:click=move |_| {
                                    let eid = ev_item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/calendar/events/{eid}")).await.is_ok() {
                                            set_events.update(|l| l.retain(|x| x.id != eid));
                                        }
                                    });
                                }
                            >"×"</button>
                        </li>
                    </For>
                </ul>
            </GlassCard>
        </div>
    }
}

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
        } else {
            set_workouts.set(Vec::new());
            set_meals.set(Vec::new());
            set_water.set(0);
            set_steps.set(0);
        }
    });

    let persist_health = move |w: i16, s: i32, sh: String, sq: i16| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let parsed_sh = Decimal::from_str_exact(sh.trim()).ok();
        api::spawn(async move {
            let body = UpsertHealthLogRequest {
                logged_on: today,
                water_glasses: w.clamp(0, 30),
                sleep_hours: parsed_sh,
                sleep_quality: Some(sq.clamp(1, 5)),
                steps: s.max(0),
                notes: None,
            };
            if let Err(e) = api::send_json::<_, HealthLog>("PUT", "/api/health-logs", &body).await {
                auth.show_toast(e);
            }
        });
    };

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
                Ok(created) => set_workouts.update(|l| l.insert(0, created)),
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
        let text = meal_input.get().trim().to_string();
        if text.is_empty() {
            return;
        }
        let mt = meal_type.get();
        api::spawn(async move {
            let body = CreateMealBody {
                logged_on: today,
                meal_type: mt,
                description: text,
            };
            match api::send_json::<_, MealItem>("POST", "/api/meals", &body).await {
                Ok(created) => {
                    set_meals.update(|l| l.insert(0, created));
                    set_meal_input.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <div class="yc-grid-3">
            <GlassCard>
                <div class="yc-card-header">
                    <h2>"Water"</h2>
                    <span class="yc-doto yc-big-num-sm">{move || format!("{}/8", water.get())}</span>
                </div>
                <div class="yc-water-bar"><div class="yc-water-fill" style=move || format!("width: {}%", (water.get() as u16 * 100) / 8)></div></div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| {
                        let v = (water.get() + 1).min(8);
                        set_water.set(v);
                        persist_health(v, steps.get(), sleep_hrs.get(), sleep_quality.get());
                    }>"+1 glass"</button>
                    <button type="button" class="yc-btn" on:click=move |_| {
                        set_water.set(0);
                        persist_health(0, steps.get(), sleep_hrs.get(), sleep_quality.get());
                    }>"Reset"</button>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Sleep"</h2>
                <input type="text" class="yc-input yc-spacer-top" prop:value=sleep_hrs on:input=move |ev| set_sleep_hrs.set(event_target_value(&ev))/>
                <p class="yc-muted yc-spacer-top">"Quality (1–5):"</p>
                <div class="yc-tabs yc-spacer-top">
                    {(1..=5i16).map(|q| view! {
                        <button type="button" class=move || if sleep_quality.get() == q { "yc-tab active" } else { "yc-tab" } on:click=move |_| {
                            set_sleep_quality.set(q);
                            persist_health(water.get(), steps.get(), sleep_hrs.get(), q);
                        }>{q}</button>
                    }).collect_view()}
                </div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary yc-btn-sm" on:click=move |_| persist_health(water.get(), steps.get(), sleep_hrs.get(), sleep_quality.get())>"Save sleep"</button>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Steps"</h2>
                <div class="yc-doto yc-big-num">{move || steps.get()}</div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| {
                        let s = steps.get() + 1000;
                        set_steps.set(s);
                        persist_health(water.get(), s, sleep_hrs.get(), sleep_quality.get());
                    }>"+1,000"</button>
                    <button type="button" class="yc-btn" on:click=move |_| {
                        let s = steps.get() + 5000;
                        set_steps.set(s);
                        persist_health(water.get(), s, sleep_hrs.get(), sleep_quality.get());
                    }>"+5,000"</button>
                    <button type="button" class="yc-btn" on:click=move |_| {
                        set_steps.set(0);
                        persist_health(water.get(), 0, sleep_hrs.get(), sleep_quality.get());
                    }>"Reset"</button>
                </div>
            </GlassCard>
        </div>

        <div class="yc-grid-2">
            <GlassCard>
                <h2>"Workouts"</h2>
                <div class="yc-tabs yc-wrap yc-spacer-top">
                    {WORKOUT_TYPES.into_iter().map(|wt| view! {
                        <button type="button" class=move || if workout_type.get() == wt { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_workout_type.set(wt.to_string())>{wt}</button>
                    }).collect_view()}
                </div>
                <div class="yc-btn-row">
                    {[15i32, 30, 45, 60, 90].into_iter().map(|mins| view! {
                        <button type="button" class=move || if duration.get() == mins { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_duration.set(mins)>{format!("{mins}m")}</button>
                    }).collect_view()}
                    <button type="button" class="yc-btn yc-btn-primary" on:click=log_workout>"Log workout"</button>
                </div>
                <ul class="yc-list">
                    <For each=move || workouts.get() key=|w| w.id let:w>
                        <li class="yc-list-item">
                            <span>{format!("{} — {} min", w.workout_type, w.duration_minutes)}</span>
                            <button type="button" class="yc-icon-btn" on:click=move |_| {
                                let wid = w.id;
                                api::spawn(async move {
                                    if api::send_empty("DELETE", &format!("/api/workouts/{wid}")).await.is_ok() {
                                        set_workouts.update(|l| l.retain(|x| x.id != wid));
                                    }
                                });
                            }>"×"</button>
                        </li>
                    </For>
                </ul>
            </GlassCard>

            <GlassCard>
                <h2>"Meals & Groceries"</h2>
                <form class="yc-inline-form" on:submit=add_meal>
                    <select class="yc-input" style="max-width:130px" on:change=move |ev| set_meal_type.set(event_target_value(&ev))>
                        <option>"Breakfast"</option>
                        <option>"Lunch"</option>
                        <option>"Dinner"</option>
                        <option>"Snack"</option>
                        <option>"Grocery"</option>
                    </select>
                    <input type="text" class="yc-input" placeholder="Meal or grocery item..." prop:value=meal_input on:input=move |ev| set_meal_input.set(event_target_value(&ev))/>
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <ul class="yc-list">
                    <For each=move || meals.get() key=|m| (m.id, m.checked) let:item>
                        <li class="yc-list-item">
                            <label class="yc-check-row">
                                <input type="checkbox" prop:checked=item.checked on:change=move |_| {
                                    let mid = item.id;
                                    let next = !item.checked;
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/meals/{mid}"), &CheckedBody { checked: next }).await.is_ok() {
                                            set_meals.update(|l| { if let Some(m) = l.iter_mut().find(|x| x.id == mid) { m.checked = next; } });
                                        }
                                    });
                                }/>
                                <span class=if item.checked { "yc-done" } else { "" }>{format!("{}: {}", item.meal_type, item.description)}</span>
                            </label>
                            <button type="button" class="yc-icon-btn" on:click=move |_| {
                                let mid = item.id;
                                api::spawn(async move {
                                    if api::send_empty("DELETE", &format!("/api/meals/{mid}")).await.is_ok() {
                                        set_meals.update(|l| l.retain(|x| x.id != mid));
                                    }
                                });
                            }>"×"</button>
                        </li>
                    </For>
                </ul>
            </GlassCard>
        </div>
    }
}

#[component]
pub fn ContentPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (items, set_items) = signal(Vec::<ContentItem>::new());
    let (title, set_title) = signal(String::new());
    let (platform, set_platform) = signal("YouTube".to_string());
    let (status_filter, set_status_filter) = signal("all");

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<ContentItem>>("/api/content").await {
                    set_items.set(list);
                }
            });
        } else {
            set_items.set(Vec::new());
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
                Ok(created) => {
                    set_items.update(|l| l.insert(0, created));
                    set_title.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <GlassCard>
            <div class="yc-card-header">
                <div>
                    <h1>"Content Planner"</h1>
                    <p class="yc-muted">"Track ideas, drafts, scheduled posts, and published pieces."</p>
                </div>
                <div class="yc-tabs">
                    {[("all", "All"), ("idea", "Idea"), ("draft", "Draft"), ("scheduled", "Scheduled"), ("published", "Published")].into_iter().map(|(k, label)| view! {
                        <button type="button" class=move || if status_filter.get() == k { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_status_filter.set(k)>{label}</button>
                    }).collect_view()}
                </div>
            </div>
            <form class="yc-inline-form" on:submit=add_item>
                <input type="text" class="yc-input" placeholder="Content idea or title..." prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <select class="yc-input" style="max-width:160px" on:change=move |ev| set_platform.set(event_target_value(&ev))>
                    <option>"YouTube"</option>
                    <option>"Instagram"</option>
                    <option>"TikTok"</option>
                    <option>"Blog"</option>
                    <option>"Newsletter"</option>
                    <option>"LinkedIn"</option>
                </select>
                <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
            </form>
            <Show
                when=move || !items.get().is_empty()
                fallback=move || view! {
                    <p class="yc-empty">{move || if auth.user_id.get().is_none() { "Sign in to plan and persist your content pipeline." } else { "No content items yet. Add your first idea above." }}</p>
                }
            >
                <ul class="yc-list">
                    <For
                        each=move || {
                            let f = status_filter.get();
                            items.get().into_iter().filter(|x| f == "all" || x.status.eq_ignore_ascii_case(f)).collect::<Vec<_>>()
                        }
                        key=|x| (x.id, x.status.clone())
                        let:item
                    >
                        <li class="yc-list-item">
                            <div>
                                <strong>{item.title.clone()}</strong>
                                <div class="yc-muted">{format!("{} · {}", item.platform, item.status)}</div>
                            </div>
                            <div class="yc-btn-row" style="margin-top:0">
                                <button type="button" class="yc-btn" on:click=move |_| {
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
                                }>"Advance status"</button>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let cid = item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/content/{cid}")).await.is_ok() {
                                            set_items.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </li>
                    </For>
                </ul>
            </Show>
        </GlassCard>
    }
}

#[component]
pub fn VisionBoardPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (cards, set_cards) = signal(Vec::<VisionBoardItem>::new());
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
        } else {
            set_cards.set(Vec::new());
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
                Ok(created) => {
                    set_cards.update(|l| l.insert(0, created));
                    set_title.set(String::new());
                    set_note.set(String::new());
                    set_img_url.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <GlassCard>
            <h1>"Vision Board"</h1>
            <p class="yc-muted">"Pin affirmations, validated https:// images, and 2027 visual inspiration."</p>
            <form class="yc-inline-form yc-spacer-top" on:submit=add_card>
                <input type="text" class="yc-input" placeholder="Vision title..." prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <input type="text" class="yc-input" placeholder="Affirmation or note..." prop:value=note on:input=move |ev| set_note.set(event_target_value(&ev))/>
                <input type="url" class="yc-input" placeholder="Optional https:// image URL" prop:value=img_url on:input=move |ev| set_img_url.set(event_target_value(&ev))/>
                <button type="submit" class="yc-btn yc-btn-primary">"Pin card"</button>
            </form>
            <Show
                when=move || !cards.get().is_empty()
                fallback=move || view! {
                    <p class="yc-empty">{move || if auth.user_id.get().is_none() { "Sign in to save your vision board cards." } else { "Your vision board is empty. Pin your first card above." }}</p>
                }
            >
                <div class="yc-grid-3 yc-spacer-top">
                    <For each=move || cards.get() key=|c| c.id let:c>
                        <div class="yc-subcard">
                            {if let Some(url) = c.image_url.clone().filter(|u| !u.is_empty()) {
                                view! { <img src=url alt=c.title.clone() style="width:100%;height:140px;object-fit:cover;border-radius:10px;"/> }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            <div class="yc-card-header" style="margin-bottom:0">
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
                            <p class="yc-muted">{c.note.clone()}</p>
                        </div>
                    </For>
                </div>
            </Show>
        </GlassCard>
    }
}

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
        } else {
            set_saved.set(Vec::new());
        }
    });

    let save_reset = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let mk = month_key.get().trim().to_string();
        if yearcraft_shared::validation::validate_month_year(&mk).is_err() {
            auth.show_toast("Please choose a valid month (YYYY-MM).");
            return;
        }
        let w = wins.get();
        let ch = challenges.get();
        let ls = lessons.get();
        let pr = priorities.get();
        api::spawn(async move {
            let body = UpsertMonthlyResetBody {
                month_year: mk,
                achievements: w,
                challenges: ch,
                lessons: ls,
                next_priorities: pr,
            };
            match api::send_json::<_, MonthlyReset>("PUT", "/api/monthly-resets", &body).await {
                Ok(entry) => {
                    set_saved.update(|l| {
                        l.retain(|x| x.month_year != entry.month_year);
                        l.insert(0, entry);
                    });
                    auth.show_toast("Monthly reflection saved.");
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <GlassCard>
            <div class="yc-card-header">
                <div>
                    <h1>"Monthly Reset"</h1>
                    <p class="yc-muted">"Pause, reflect on your month, and set intentional priorities for the next."</p>
                </div>
                <input type="month" class="yc-input" style="max-width:170px" prop:value=month_key on:input=move |ev| set_month_key.set(event_target_value(&ev))/>
            </div>
            <div class="yc-grid-2 yc-spacer-top">
                <textarea class="yc-textarea" rows="3" placeholder="Achievements & wins..." prop:value=wins on:input=move |ev| set_wins.set(event_target_value(&ev))></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Challenges & friction..." prop:value=challenges on:input=move |ev| set_challenges.set(event_target_value(&ev))></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Lessons learned..." prop:value=lessons on:input=move |ev| set_lessons.set(event_target_value(&ev))></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Top priorities for next month..." prop:value=priorities on:input=move |ev| set_priorities.set(event_target_value(&ev))></textarea>
            </div>
            <div class="yc-btn-row">
                <button type="button" class="yc-btn yc-btn-primary" on:click=save_reset>"Save Reflection"</button>
            </div>
            <Show when=move || !saved.get().is_empty()>
                <ul class="yc-list yc-spacer-top">
                    <For each=move || saved.get() key=|e| e.month_year.clone() let:entry>
                        <li class="yc-list-item">
                            <div>
                                <strong class="yc-doto">{entry.month_year.clone()}</strong>
                                <div class="yc-muted">{format!("Wins: {} · Next: {}", entry.achievements, entry.next_priorities)}</div>
                            </div>
                        </li>
                    </For>
                </ul>
            </Show>
        </GlassCard>
    }
}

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
        } else {
            set_sessions.set(Vec::new());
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
                    auth.show_toast("Preferences saved to Neon PostgreSQL.");
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let presets = [
        ("Lavender Sky", "#e0c3fc", "#8ec5fc"),
        ("Peach Dawn", "#ffecd2", "#fcb69f"),
        ("Sage Mist", "#d4fc79", "#96e6a1"),
        ("Ocean Breeze", "#a1c4fd", "#c2e9fb"),
        ("Rose Quartz", "#fbc2eb", "#a6c1ee"),
    ];

    view! {
        <div class="yc-grid-2">
            <GlassCard>
                <h1>"Settings"</h1>
                <p class="yc-muted">"Personalize your name, 2027 word, and two favorite theme colors."</p>
                <div class="yc-subcard yc-spacer-top">
                    <label class="yc-eyebrow">"Display Name"</label>
                    <input type="text" class="yc-input" placeholder="Your name" prop:value=move || auth.display_name.get() on:input=move |ev| auth.display_name.set(event_target_value(&ev))/>
                    <label class="yc-eyebrow yc-spacer-top">"Word for 2027"</label>
                    <input type="text" class="yc-input" placeholder="e.g. Bloom" prop:value=move || auth.year_word.get() on:input=move |ev| auth.year_word.set(event_target_value(&ev))/>
                    <div class="yc-grid-2 yc-spacer-top">
                        <div>
                            <label class="yc-eyebrow">"Primary Color"</label>
                            <input type="color" class="yc-input" style="height:42px;padding:4px" prop:value=move || auth.primary_color.get() on:input=move |ev| auth.primary_color.set(event_target_value(&ev))/>
                        </div>
                        <div>
                            <label class="yc-eyebrow">"Secondary Color"</label>
                            <input type="color" class="yc-input" style="height:42px;padding:4px" prop:value=move || auth.secondary_color.get() on:input=move |ev| auth.secondary_color.set(event_target_value(&ev))/>
                        </div>
                    </div>
                    <div class="yc-mood-row">
                        {presets.into_iter().map(|(label, c1, c2)| view! {
                            <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                auth.primary_color.set(c1.to_string());
                                auth.secondary_color.set(c2.to_string());
                            }>{label}</button>
                        }).collect_view()}
                    </div>
                    <div class="yc-btn-row">
                        <button type="button" class="yc-btn yc-btn-primary" on:click=save_prefs>"Save Preferences"</button>
                    </div>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Appearance & Security"</h2>
                <div class="yc-subcard yc-spacer-top">
                    <div class="yc-card-header" style="margin-bottom:0">
                        <span>"Theme mode"</span>
                        <div class="yc-tabs">
                            <button type="button" class=move || if auth.theme_mode.get() == "light" { "yc-tab active" } else { "yc-tab" } on:click=move |_| auth.theme_mode.set("light".into())>"Light"</button>
                            <button type="button" class=move || if auth.theme_mode.get() == "dark" { "yc-tab active" } else { "yc-tab" } on:click=move |_| auth.theme_mode.set("dark".into())>"Dark"</button>
                        </div>
                    </div>
                    <label class="yc-check-row yc-spacer-top">
                        <input type="checkbox" prop:checked=move || auth.reduced_motion.get() on:change=move |_| auth.reduced_motion.update(|r| *r = !*r)/>
                        <span>"Reduce motion & animations"</span>
                    </label>
                </div>
                <div class="yc-subcard yc-spacer-top" style=move || format!("background: linear-gradient(135deg, {}, {}); min-height: 92px; justify-content: center;", auth.primary_color.get(), auth.secondary_color.get())>
                    <strong class="yc-serif" style="font-size:1.2rem;color:#1e293b">{move || format!("2027 · {}", auth.year_word.get())}</strong>
                    <span style="color:#334155;font-size:0.9rem">{move || if auth.display_name.get().trim().is_empty() { "Live gradient preview".to_string() } else { format!("Crafted for {}", auth.display_name.get()) }}</span>
                </div>
                <Show when=move || !sessions.get().is_empty()>
                    <div class="yc-subcard yc-spacer-top">
                        <h3>"Active Sessions"</h3>
                        <ul class="yc-list">
                            <For each=move || sessions.get() key=|s| s.id let:s>
                                <li class="yc-list-item">
                                    <span class="yc-muted yc-ellipsis">
                                        {if s.is_current { "This device (current)".to_string() } else { s.user_agent.clone().unwrap_or_else(|| "Browser session".into()) }}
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
                    </div>
                </Show>
            </GlassCard>
        </div>
    }
}
