//! Interactive YearCraft module pages powered by reactive Leptos signals.
//! No fabricated personal data is pre-populated; new workspaces start clean.

use crate::components::GlassCard;
use chrono::{Datelike, Local, NaiveDate};
use leptos::prelude::*;
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use yearcraft_shared::{
    calc::{build_year_dots, overall_goal_progress, savings_fill_percent},
    MoodLevel, WORKOUT_TYPES,
};

#[derive(Clone, Debug)]
struct LocalTask {
    id: u64,
    title: String,
    done: bool,
}

#[derive(Clone, Debug)]
struct LocalHabit {
    id: u64,
    name: String,
    done: bool,
    streak: u32,
}

#[derive(Clone, Debug)]
struct LocalGoal {
    id: u64,
    title: String,
    category: String,
    progress: i16,
}

#[derive(Clone, Debug)]
struct LocalTx {
    id: u64,
    category: String,
    amount: Decimal,
    is_income: bool,
}

#[component]
pub fn TodayPage() -> impl IntoView {
    let today = Local::now().date_naive();
    let today_label = today.format("%A, %d %B %Y").to_string();

    let (tasks, set_tasks) = signal(Vec::<LocalTask>::new());
    let (task_input, set_task_input) = signal(String::new());
    let (next_task_id, set_next_task_id) = signal(1u64);

    let (habits, set_habits) = signal(Vec::<LocalHabit>::new());
    let (habit_input, set_habit_input) = signal(String::new());
    let (habit_filter, set_habit_filter) = signal("all");
    let (next_habit_id, set_next_habit_id) = signal(1u64);

    let (selected_mood, set_selected_mood) = signal(Option::<MoodLevel>::None);
    let (water, set_water) = signal(0u8);
    let (journal, set_journal) = signal(String::new());

    let done_habits = move || habits.get().iter().filter(|h| h.done).count();
    let total_habits = move || habits.get().len();
    let habit_pct = move || {
        (done_habits() * 100)
            .checked_div(total_habits())
            .unwrap_or(0) as u8
    };

    let add_task = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = task_input.get().trim().to_string();
        if !text.is_empty() {
            let id = next_task_id.get();
            set_next_task_id.set(id + 1);
            set_tasks.update(|list| {
                list.push(LocalTask {
                    id,
                    title: text,
                    done: false,
                })
            });
            set_task_input.set(String::new());
        }
    };

    let add_habit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = habit_input.get().trim().to_string();
        if !text.is_empty() {
            let id = next_habit_id.get();
            set_next_habit_id.set(id + 1);
            set_habits.update(|list| {
                list.push(LocalHabit {
                    id,
                    name: text,
                    done: false,
                    streak: 0,
                })
            });
            set_habit_input.set(String::new());
        }
    };

    view! {
        <GlassCard class="yc-hero">
            <div class="yc-hero-top">
                <div>
                    <div class="yc-eyebrow">{today_label}</div>
                    <h1>"Welcome to your day"</h1>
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
                    fallback=|| view! { <p class="yc-empty">"No tasks yet. Add your first focus item above."</p> }
                >
                    <ul class="yc-list">
                        <For
                            each=move || tasks.get()
                            key=|t| t.id
                            let:task
                        >
                            <li class="yc-list-item">
                                <label class="yc-check-row">
                                    <input
                                        type="checkbox"
                                        prop:checked=task.done
                                        on:change=move |_| {
                                            set_tasks.update(|list| {
                                                if let Some(t) = list.iter_mut().find(|x| x.id == task.id) {
                                                    t.done = !t.done;
                                                }
                                            });
                                        }
                                    />
                                    <span class=move || if task.done { "yc-done" } else { "" }>{task.title.clone()}</span>
                                </label>
                                <button
                                    type="button"
                                    class="yc-icon-btn"
                                    aria-label="Delete task"
                                    on:click=move |_| set_tasks.update(|list| list.retain(|x| x.id != task.id))
                                >
                                    "×"
                                </button>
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
                    fallback=|| view! { <p class="yc-empty">"No habits tracked yet. Add up to 4 core daily habits."</p> }
                >
                    <ul class="yc-list">
                        <For
                            each=move || {
                                let filter = habit_filter.get();
                                habits.get().into_iter().filter(|h| match filter {
                                    "todo" => !h.done,
                                    "done" => h.done,
                                    _ => true,
                                }).collect::<Vec<_>>()
                            }
                            key=|h| h.id
                            let:habit
                        >
                            <li class="yc-list-item">
                                <label class="yc-check-row">
                                    <input
                                        type="checkbox"
                                        prop:checked=habit.done
                                        on:change=move |_| {
                                            set_habits.update(|list| {
                                                if let Some(h) = list.iter_mut().find(|x| x.id == habit.id) {
                                                    h.done = !h.done;
                                                    if h.done { h.streak += 1; } else { h.streak = h.streak.saturating_sub(1); }
                                                }
                                            });
                                        }
                                    />
                                    <span class=move || if habit.done { "yc-done" } else { "" }>{habit.name.clone()}</span>
                                </label>
                                <span class="yc-muted">{format!("{}d streak", habit.streak)}</span>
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
                                on:click=move |_| set_selected_mood.set(Some(m))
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
                <p class="yc-muted">"Tap to fill a glass (resets daily)."</p>
                <div class="yc-water-bar" role="progressbar" aria-valuemin="0" aria-valuemax="8" aria-valuenow=move || water.get()>
                    <div class="yc-water-fill" style=move || format!("width: {}%", (water.get() as u16 * 100) / 8)></div>
                </div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_water.update(|w| *w = (*w + 1).min(8))>"+1 glass"</button>
                    <button type="button" class="yc-btn" on:click=move |_| set_water.set(0)>"Reset"</button>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Quick Journal"</h2>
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

/// Interactive SVG mountain-climbing progression driven by real progress (0..=100).
#[component]
pub fn MountainSvg(progress: Signal<u8>) -> impl IntoView {
    let climber_pos = move || {
        let p = progress.get().min(100) as f32 / 100.0;
        let x = 80.0 + p * 320.0;
        let y = 148.0 - p * 106.0;
        (x, y)
    };

    view! {
        <svg class="yc-mountain" viewBox="0 0 800 170" role="img" aria-label="Mountain climbing goal progression">
            <defs>
                <linearGradient id="ycPeak" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="rgba(255,255,255,0.85)"/>
                    <stop offset="100%" stop-color="rgba(99,102,241,0.35)"/>
                </linearGradient>
            </defs>
            <polygon points="0,170 220,70 400,40 580,85 800,170" fill="url(#ycPeak)"/>
            <polygon points="120,170 400,40 660,170" fill="rgba(255,255,255,0.28)"/>
            <line x1="80" y1="148" x2="400" y2="42" stroke="rgba(99,102,241,0.45)" stroke-width="2" stroke-dasharray="5 5"/>
            <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="8" fill="#6366f1" stroke="#fff" stroke-width="2.5"/>
            <circle cx="400" cy="40" r="5" fill="#10b981"/>
        </svg>
    }
}

#[component]
pub fn GoalsPage() -> impl IntoView {
    let (goals, set_goals) = signal(Vec::<LocalGoal>::new());
    let (title, set_title) = signal(String::new());
    let (next_id, set_next_id) = signal(1u64);

    let overall = Signal::derive(move || {
        let vals: Vec<i16> = goals.get().iter().map(|g| g.progress).collect();
        overall_goal_progress(&vals)
    });

    let add_goal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let t = title.get().trim().to_string();
        if !t.is_empty() {
            let id = next_id.get();
            set_next_id.set(id + 1);
            set_goals.update(|list| {
                list.push(LocalGoal {
                    id,
                    title: t,
                    category: "Personal".into(),
                    progress: 0,
                })
            });
            set_title.set(String::new());
        }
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
                fallback=|| view! { <p class="yc-empty">"No goals added yet. Start with your top 3 priorities for 2027."</p> }
            >
                <div class="yc-grid-3">
                    <For each=move || goals.get() key=|g| g.id let:goal>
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
                                <button type="button" class="yc-btn" on:click=move |_| set_goals.update(|l| {
                                    if let Some(g) = l.iter_mut().find(|x| x.id == goal.id) { g.progress = (g.progress - 10).max(0); }
                                })>"-10%"</button>
                                <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_goals.update(|l| {
                                    if let Some(g) = l.iter_mut().find(|x| x.id == goal.id) { g.progress = (g.progress + 10).min(100); }
                                })>"+10%"</button>
                                <button type="button" class="yc-icon-btn" on:click=move |_| set_goals.update(|l| l.retain(|x| x.id != goal.id))>"×"</button>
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
    let (txs, set_txs) = signal(Vec::<LocalTx>::new());
    let (category, set_category) = signal(String::new());
    let (amount_str, set_amount_str) = signal(String::new());
    let (is_income, set_is_income) = signal(true);
    let (next_id, set_next_id) = signal(1u64);
    let (target_str, set_target_str) = signal("1000.00".to_string());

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
        let Ok(amt) = Decimal::from_str_exact(amount_str.get().trim()) else {
            return;
        };
        if amt <= Decimal::ZERO {
            return;
        }
        let cat = category.get().trim().to_string();
        if cat.is_empty() {
            return;
        }
        let id = next_id.get();
        set_next_id.set(id + 1);
        set_txs.update(|list| {
            list.push(LocalTx {
                id,
                category: cat,
                amount: amt.round_dp(2),
                is_income: is_income.get(),
            })
        });
        set_category.set(String::new());
        set_amount_str.set(String::new());
    };

    view! {
        <div class="yc-grid-2">
            <GlassCard>
                <h1>"Finances"</h1>
                <p class="yc-muted">"Exact decimal tracking — zero floating-point drift."</p>
                <div class="yc-grid-3 yc-spacer-top">
                    <div class="yc-subcard"><span class="yc-muted">"Income"</span><div class="yc-doto yc-big-num-sm">{move || format!("${:.2}", totals().0)}</div></div>
                    <div class="yc-subcard"><span class="yc-muted">"Expenses"</span><div class="yc-doto yc-big-num-sm">{move || format!("${:.2}", totals().1)}</div></div>
                    <div class="yc-subcard"><span class="yc-muted">"Net"</span><div class="yc-doto yc-big-num-sm">{move || format!("${:.2}", totals().2)}</div></div>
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
                                    <span class="yc-doto">{if tx.is_income { format!("+${:.2}", tx.amount) } else { format!("-${:.2}", tx.amount) }}</span>
                                    <button
                                        type="button"
                                        class="yc-icon-btn"
                                        aria-label="Delete transaction"
                                        on:click=move |_| set_txs.update(|list| list.retain(|x| x.id != tx.id))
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
                    <label class="yc-muted">"Goal ($):"</label>
                    <input type="text" class="yc-input" prop:value=target_str on:input=move |ev| set_target_str.set(event_target_value(&ev))/>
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
    let year = 2027;
    let dots = build_year_dots(year, &BTreeMap::new());

    view! {
        <GlassCard>
            <div class="yc-card-header">
                <div>
                    <h1>"Year in Dots — 2027"</h1>
                    <p class="yc-muted">"One dot for every day of the year. Unrecorded days stay neutral."</p>
                </div>
                <span class="yc-doto yc-big-num-sm">{format!("{} days", dots.len())}</span>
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
                {dots.into_iter().map(|dot| {
                    let label = format!("{} — {}", dot.date.format("%b %d, %Y"), dot.mood.map(|m| m.label()).unwrap_or("Unrecorded"));
                    let bg = dot.mood.map(|m| m.color_hex()).unwrap_or("rgba(100,116,139,0.22)");
                    view! {
                        <span class="yc-year-dot" title=label.clone() aria-label=label style=format!("background: {}", bg)></span>
                    }
                }).collect_view()}
            </div>
        </GlassCard>
    }
}

#[component]
pub fn CalendarPage() -> impl IntoView {
    let today = Local::now().date_naive();
    let days = (1..=31u32).collect::<Vec<_>>();
    view! {
        <GlassCard>
            <h1>{format!("Calendar — {}", today.format("%B %Y"))}</h1>
            <p class="yc-muted">"Tap a day to plan events, task deadlines, and review mood indicators."</p>
            <div class="yc-cal-grid yc-spacer-top">
                {days.into_iter().map(|d| {
                    let is_today = d == today.day();
                    let _ = NaiveDate::from_ymd_opt(today.year(), today.month(), d);
                    view! {
                        <div class=if is_today { "yc-cal-cell today" } else { "yc-cal-cell" }>
                            <span class="yc-doto">{d}</span>
                        </div>
                    }
                }).collect_view()}
            </div>
        </GlassCard>
    }
}

#[component]
pub fn HealthPage() -> impl IntoView {
    let (sleep_hrs, set_sleep_hrs) = signal("7.5".to_string());
    let (steps, set_steps) = signal(0u32);
    let (workout_type, set_workout_type) = signal("Walk".to_string());

    view! {
        <div class="yc-grid-3">
            <GlassCard>
                <h2>"Sleep"</h2>
                <input type="text" class="yc-input yc-spacer-top" prop:value=sleep_hrs on:input=move |ev| set_sleep_hrs.set(event_target_value(&ev))/>
                <p class="yc-muted">"hours logged"</p>
            </GlassCard>
            <GlassCard>
                <h2>"Steps"</h2>
                <div class="yc-doto yc-big-num">{move || steps.get()}</div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_steps.update(|s| *s += 1000)>"+1,000"</button>
                    <button type="button" class="yc-btn" on:click=move |_| set_steps.set(0)>"Reset"</button>
                </div>
            </GlassCard>
            <GlassCard>
                <h2>"Workouts"</h2>
                <div class="yc-tabs yc-wrap yc-spacer-top">
                    {WORKOUT_TYPES.into_iter().map(|wt| view! {
                        <button
                            type="button"
                            class=move || if workout_type.get() == wt { "yc-tab active" } else { "yc-tab" }
                            on:click=move |_| set_workout_type.set(wt.to_string())
                        >{wt}</button>
                    }).collect_view()}
                </div>
            </GlassCard>
        </div>
    }
}

#[component]
pub fn ContentPage() -> impl IntoView {
    view! {
        <GlassCard>
            <h1>"Content Planner"</h1>
            <p class="yc-muted">"Organize ideas, drafts, scheduled posts, and platform notes."</p>
            <p class="yc-empty">"No content items yet. Connect your database to persist drafts across devices."</p>
        </GlassCard>
    }
}

#[component]
pub fn VisionBoardPage() -> impl IntoView {
    view! {
        <GlassCard>
            <h1>"Vision Board"</h1>
            <p class="yc-muted">"Upload validated imagery, attach inspirational notes, and link cards to your 2027 goals."</p>
            <p class="yc-empty">"Your board is ready for your first image or affirmation."</p>
        </GlassCard>
    }
}

#[component]
pub fn MonthlyResetPage() -> impl IntoView {
    view! {
        <GlassCard>
            <h1>"Monthly Reset"</h1>
            <p class="yc-muted">"Pause, reflect on your month, and set intentional priorities for the next."</p>
            <div class="yc-grid-2 yc-spacer-top">
                <textarea class="yc-textarea" rows="3" placeholder="Achievements & wins..."></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Challenges & friction..."></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Lessons learned..."></textarea>
                <textarea class="yc-textarea" rows="3" placeholder="Top priorities for next month..."></textarea>
            </div>
        </GlassCard>
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    view! {
        <GlassCard>
            <h1>"Settings"</h1>
            <p class="yc-muted">"Customize your planner word, gradient colors, theme mode, privacy, and data exports."</p>
            <div class="yc-grid-2 yc-spacer-top">
                <div class="yc-subcard">
                    <h3>"Personalization"</h3>
                    <p class="yc-muted">"Edit your name, 2027 word, and two favorite theme colors."</p>
                </div>
                <div class="yc-subcard">
                    <h3>"Security & Privacy"</h3>
                    <p class="yc-muted">"Manage active sessions, export JSON data, or delete your account."</p>
                </div>
            </div>
        </GlassCard>
    }
}
