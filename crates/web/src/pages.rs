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

            // Sky wash & soft sun
            <rect width="800" height="180" fill="url(#ycSky)"/>
            <circle cx="655" cy="54" r="30" fill="#fef3c7" fill-opacity="0.75"/>
            <circle cx="655" cy="54" r="46" fill="#fef3c7" fill-opacity="0.25"/>

            // Soft clouds
            <ellipse cx="155" cy="48" rx="42" ry="12" fill="#ffffff" fill-opacity="0.62"/>
            <ellipse cx="180" cy="42" rx="28" ry="10" fill="#ffffff" fill-opacity="0.58"/>
            <ellipse cx="520" cy="40" rx="48" ry="13" fill="#ffffff" fill-opacity="0.55"/>

            // Distant ridge
            <polygon points="0,180 120,104 235,126 365,68 485,112 610,74 730,118 800,98 800,180" fill="url(#ycFarPeak)"/>

            // Main summit peak + shaded face + snow cap
            <polygon points="40,180 400,42 745,180" fill="url(#ycMainPeak)"/>
            <polygon points="400,42 745,180 455,180" fill="#4f46e5" fill-opacity="0.16"/>
            <polygon points="348,62 400,42 456,64 426,72 400,60 374,73" fill="url(#ycSnow)"/>

            // Foreground rolling base
            <path d="M0,158 Q180,136 360,156 T800,148 L800,180 L0,180 Z" fill="url(#ycMeadow)"/>

            // Climbing trail path
            <path d="M96,152 Q210,130 280,102 T400,44" fill="none" stroke="#ffffff" stroke-width="2.5" stroke-dasharray="5 6" stroke-linecap="round" stroke-opacity="0.88"/>

            // Summit flag
            <line x1="400" y1="42" x2="400" y2="20" stroke="#4f46e5" stroke-width="2"/>
            <polygon points="400,20 422,26 400,33" fill="#10b981"/>

            // Subtle pine silhouettes
            <polygon points="615,152 623,128 631,152" fill="#4f46e5" fill-opacity="0.28"/>
            <polygon points="632,155 639,136 646,155" fill="#4f46e5" fill-opacity="0.22"/>
            <polygon points="56,156 64,132 72,156" fill="#4f46e5" fill-opacity="0.24"/>

            // Live climber marker (moves from base to summit based on real progress)
            <g>
                <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="14" fill="#6366f1" fill-opacity="0.22"/>
                <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="8" fill="#6366f1" stroke="#ffffff" stroke-width="3"/>
            </g>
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
    let (year, set_year) = signal(today.year());
    let (month, set_month) = signal(today.month());
    let (selected_day, set_selected_day) = signal(today.day());
    let (events, set_events) = signal(Vec::<(u64, NaiveDate, String)>::new());
    let (event_input, set_event_input) = signal(String::new());
    let (next_id, set_next_id) = signal(1u64);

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
        let text = event_input.get().trim().to_string();
        if !text.is_empty() {
            let id = next_id.get();
            set_next_id.set(id + 1);
            let date = selected_date();
            set_events.update(|list| list.push((id, date, text)));
            set_event_input.set(String::new());
        }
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
                        for _ in 0..offset {
                            cells.push(None);
                        }
                        for d in 1..=max_d {
                            cells.push(Some(d));
                        }
                        cells.into_iter().map(|opt| match opt {
                            None => view! { <div></div> }.into_any(),
                            Some(d) => {
                                let is_today = y == today.year() && m == today.month() && d == today.day();
                                let is_sel = d == selected_day.get();
                                let cell_date = NaiveDate::from_ymd_opt(y, m, d).unwrap_or(today);
                                let has_ev = events.get().iter().any(|(_, ed, _)| *ed == cell_date);
                                let cls = if is_sel || is_today { "yc-cal-cell today" } else { "yc-cal-cell" };
                                view! {
                                    <button
                                        type="button"
                                        class=cls
                                        style="cursor:pointer;text-align:left;"
                                        on:click=move |_| set_selected_day.set(d)
                                    >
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
                    <input
                        type="text"
                        class="yc-input"
                        placeholder="Add an event or plan..."
                        prop:value=event_input
                        on:input=move |ev| set_event_input.set(event_target_value(&ev))
                    />
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <ul class="yc-list">
                    <For
                        each=move || {
                            let target = selected_date();
                            events.get().into_iter().filter(|(_, d, _)| *d == target).collect::<Vec<_>>()
                        }
                        key=|(id, _, _)| *id
                        let:ev_item
                    >
                        <li class="yc-list-item">
                            <span>{ev_item.2.clone()}</span>
                            <button
                                type="button"
                                class="yc-icon-btn"
                                aria-label="Delete event"
                                on:click=move |_| set_events.update(|l| l.retain(|(id, _, _)| *id != ev_item.0))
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
    let (sleep_hrs, set_sleep_hrs) = signal("7.5".to_string());
    let (sleep_quality, set_sleep_quality) = signal(4u8);
    let (water, set_water) = signal(0u8);
    let (steps, set_steps) = signal(0u32);
    let (workout_type, set_workout_type) = signal("Walk".to_string());
    let (duration, set_duration) = signal(30u32);
    let (workouts, set_workouts) = signal(Vec::<(u64, String, u32)>::new());
    let (next_wid, set_next_wid) = signal(1u64);
    let (meal_input, set_meal_input) = signal(String::new());
    let (meal_type, set_meal_type) = signal("Breakfast".to_string());
    let (meals, set_meals) = signal(Vec::<(u64, String, String, bool)>::new());
    let (next_mid, set_next_mid) = signal(1u64);

    let log_workout = move |_| {
        let id = next_wid.get();
        set_next_wid.set(id + 1);
        set_workouts.update(|l| l.push((id, workout_type.get(), duration.get())));
    };

    let add_meal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = meal_input.get().trim().to_string();
        if !text.is_empty() {
            let id = next_mid.get();
            set_next_mid.set(id + 1);
            set_meals.update(|l| l.push((id, meal_type.get(), text, false)));
            set_meal_input.set(String::new());
        }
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
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_water.update(|w| *w = (*w + 1).min(8))>"+1 glass"</button>
                    <button type="button" class="yc-btn" on:click=move |_| set_water.set(0)>"Reset"</button>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Sleep"</h2>
                <input type="text" class="yc-input yc-spacer-top" prop:value=sleep_hrs on:input=move |ev| set_sleep_hrs.set(event_target_value(&ev))/>
                <p class="yc-muted">"Quality (1–5):"</p>
                <div class="yc-tabs yc-spacer-top">
                    {(1..=5u8).map(|q| view! {
                        <button type="button" class=move || if sleep_quality.get() == q { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_sleep_quality.set(q)>{q}</button>
                    }).collect_view()}
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Steps"</h2>
                <div class="yc-doto yc-big-num">{move || steps.get()}</div>
                <div class="yc-btn-row">
                    <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_steps.update(|s| *s += 1000)>"+1,000"</button>
                    <button type="button" class="yc-btn" on:click=move |_| set_steps.update(|s| *s += 5000)>"+5,000"</button>
                    <button type="button" class="yc-btn" on:click=move |_| set_steps.set(0)>"Reset"</button>
                </div>
            </GlassCard>
        </div>

        <div class="yc-grid-2">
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
                <div class="yc-btn-row">
                    {[15u32, 30, 45, 60, 90].into_iter().map(|mins| view! {
                        <button type="button" class=move || if duration.get() == mins { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_duration.set(mins)>{format!("{mins}m")}</button>
                    }).collect_view()}
                    <button type="button" class="yc-btn yc-btn-primary" on:click=log_workout>"Log workout"</button>
                </div>
                <ul class="yc-list">
                    <For each=move || workouts.get() key=|(id, _, _)| *id let:w>
                        <li class="yc-list-item">
                            <span>{format!("{} — {} min", w.1, w.2)}</span>
                            <button type="button" class="yc-icon-btn" on:click=move |_| set_workouts.update(|l| l.retain(|(id, _, _)| *id != w.0))>"×"</button>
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
                    <For each=move || meals.get() key=|(id, _, _, _)| *id let:item>
                        <li class="yc-list-item">
                            <label class="yc-check-row">
                                <input type="checkbox" prop:checked=item.3 on:change=move |_| set_meals.update(|l| {
                                    if let Some(m) = l.iter_mut().find(|(id, _, _, _)| *id == item.0) { m.3 = !m.3; }
                                })/>
                                <span class=if item.3 { "yc-done" } else { "" }>{format!("{}: {}", item.1, item.2)}</span>
                            </label>
                            <button type="button" class="yc-icon-btn" on:click=move |_| set_meals.update(|l| l.retain(|(id, _, _, _)| *id != item.0))>"×"</button>
                        </li>
                    </For>
                </ul>
            </GlassCard>
        </div>
    }
}

#[component]
pub fn ContentPage() -> impl IntoView {
    let (items, set_items) = signal(Vec::<(u64, String, String, String)>::new());
    let (title, set_title) = signal(String::new());
    let (platform, set_platform) = signal("YouTube".to_string());
    let (status_filter, set_status_filter) = signal("All");
    let (next_id, set_next_id) = signal(1u64);

    let add_item = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let t = title.get().trim().to_string();
        if !t.is_empty() {
            let id = next_id.get();
            set_next_id.set(id + 1);
            set_items.update(|l| l.push((id, t, platform.get(), "Idea".into())));
            set_title.set(String::new());
        }
    };

    view! {
        <GlassCard>
            <div class="yc-card-header">
                <div>
                    <h1>"Content Planner"</h1>
                    <p class="yc-muted">"Track ideas, drafts, scheduled posts, and published pieces."</p>
                </div>
                <div class="yc-tabs">
                    {["All", "Idea", "Draft", "Scheduled", "Published"].into_iter().map(|st| view! {
                        <button type="button" class=move || if status_filter.get() == st { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_status_filter.set(st)>{st}</button>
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
                fallback=|| view! { <p class="yc-empty">"No content items yet. Add your first idea above."</p> }
            >
                <ul class="yc-list">
                    <For
                        each=move || {
                            let f = status_filter.get();
                            items.get().into_iter().filter(|(_, _, _, s)| f == "All" || s == f).collect::<Vec<_>>()
                        }
                        key=|(id, _, _, _)| *id
                        let:item
                    >
                        <li class="yc-list-item">
                            <div>
                                <strong>{item.1.clone()}</strong>
                                <div class="yc-muted">{format!("{} · {}", item.2, item.3)}</div>
                            </div>
                            <div class="yc-btn-row" style="margin-top:0">
                                <button type="button" class="yc-btn" on:click=move |_| set_items.update(|l| {
                                    if let Some(x) = l.iter_mut().find(|(id, _, _, _)| *id == item.0) {
                                        x.3 = match x.3.as_str() {
                                            "Idea" => "Draft",
                                            "Draft" => "Scheduled",
                                            "Scheduled" => "Published",
                                            _ => "Idea",
                                        }.to_string();
                                    }
                                })>"Advance status"</button>
                                <button type="button" class="yc-icon-btn" on:click=move |_| set_items.update(|l| l.retain(|(id, _, _, _)| *id != item.0))>"×"</button>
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
    let (cards, set_cards) = signal(Vec::<(u64, String, String, String)>::new());
    let (title, set_title) = signal(String::new());
    let (note, set_note) = signal(String::new());
    let (img_url, set_img_url) = signal(String::new());
    let (next_id, set_next_id) = signal(1u64);

    let add_card = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let raw_url = img_url.get().trim().to_string();
        let safe_url = if raw_url.is_empty() {
            String::new()
        } else {
            yearcraft_shared::validation::validate_image_url(&raw_url).unwrap_or_default()
        };
        let id = next_id.get();
        set_next_id.set(id + 1);
        set_cards.update(|l| l.push((id, t, note.get().trim().to_string(), safe_url)));
        set_title.set(String::new());
        set_note.set(String::new());
        set_img_url.set(String::new());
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
                fallback=|| view! { <p class="yc-empty">"Your vision board is empty. Pin your first card above."</p> }
            >
                <div class="yc-grid-3 yc-spacer-top">
                    <For each=move || cards.get() key=|(id, _, _, _)| *id let:c>
                        <div class="yc-subcard">
                            {if !c.3.is_empty() {
                                view! { <img src=c.3.clone() alt=c.1.clone() style="width:100%;height:140px;object-fit:cover;border-radius:10px;"/> }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            <div class="yc-card-header" style="margin-bottom:0">
                                <h3>{c.1.clone()}</h3>
                                <button type="button" class="yc-icon-btn" on:click=move |_| set_cards.update(|l| l.retain(|(id, _, _, _)| *id != c.0))>"×"</button>
                            </div>
                            <p class="yc-muted">{c.2.clone()}</p>
                        </div>
                    </For>
                </div>
            </Show>
        </GlassCard>
    }
}

#[component]
pub fn MonthlyResetPage() -> impl IntoView {
    let today = Local::now().date_naive();
    let (month_key, set_month_key) = signal(today.format("%Y-%m").to_string());
    let (wins, set_wins) = signal(String::new());
    let (challenges, set_challenges) = signal(String::new());
    let (lessons, set_lessons) = signal(String::new());
    let (priorities, set_priorities) = signal(String::new());
    let (saved, set_saved) = signal(Vec::<(String, String, String)>::new());

    let save_reset = move |_| {
        let mk = month_key.get().trim().to_string();
        if yearcraft_shared::validation::validate_month_year(&mk).is_ok() {
            let w = wins.get().trim().to_string();
            let p = priorities.get().trim().to_string();
            set_saved.update(|l| {
                l.retain(|(k, _, _)| k != &mk);
                l.insert(0, (mk, w, p));
            });
        }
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
                    <For each=move || saved.get() key=|(k, _, _)| k.clone() let:entry>
                        <li class="yc-list-item">
                            <div>
                                <strong class="yc-doto">{entry.0.clone()}</strong>
                                <div class="yc-muted">{format!("Wins: {} · Next: {}", entry.1, entry.2)}</div>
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
    let (display_name, set_display_name) = signal(String::new());
    let (year_word, set_year_word) = signal("Bloom".to_string());
    let (color_1, set_color_1) = signal("#e0c3fc".to_string());
    let (color_2, set_color_2) = signal("#8ec5fc".to_string());
    let (theme_mode, set_theme_mode) = signal("light");
    let (reduced_motion, set_reduced_motion) = signal(false);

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
                    <input type="text" class="yc-input" placeholder="Your name" prop:value=display_name on:input=move |ev| set_display_name.set(event_target_value(&ev))/>
                    <label class="yc-eyebrow yc-spacer-top">"Word for 2027"</label>
                    <input type="text" class="yc-input" placeholder="e.g. Bloom" prop:value=year_word on:input=move |ev| set_year_word.set(event_target_value(&ev))/>
                    <div class="yc-grid-2 yc-spacer-top">
                        <div>
                            <label class="yc-eyebrow">"Primary Color"</label>
                            <input type="color" class="yc-input" style="height:42px;padding:4px" prop:value=color_1 on:input=move |ev| set_color_1.set(event_target_value(&ev))/>
                        </div>
                        <div>
                            <label class="yc-eyebrow">"Secondary Color"</label>
                            <input type="color" class="yc-input" style="height:42px;padding:4px" prop:value=color_2 on:input=move |ev| set_color_2.set(event_target_value(&ev))/>
                        </div>
                    </div>
                    <div class="yc-mood-row">
                        {presets.into_iter().map(|(label, c1, c2)| view! {
                            <button type="button" class="yc-btn" on:click=move |_| {
                                set_color_1.set(c1.to_string());
                                set_color_2.set(c2.to_string());
                            }>{label}</button>
                        }).collect_view()}
                    </div>
                </div>
            </GlassCard>

            <GlassCard>
                <h2>"Appearance & Security"</h2>
                <div class="yc-subcard yc-spacer-top">
                    <div class="yc-card-header" style="margin-bottom:0">
                        <span>"Theme mode"</span>
                        <div class="yc-tabs">
                            <button type="button" class=move || if theme_mode.get() == "light" { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_theme_mode.set("light")>"Light"</button>
                            <button type="button" class=move || if theme_mode.get() == "dark" { "yc-tab active" } else { "yc-tab" } on:click=move |_| set_theme_mode.set("dark")>"Dark"</button>
                        </div>
                    </div>
                    <label class="yc-check-row yc-spacer-top">
                        <input type="checkbox" prop:checked=reduced_motion on:change=move |_| set_reduced_motion.update(|r| *r = !*r)/>
                        <span>"Reduce motion & animations"</span>
                    </label>
                </div>
                <div class="yc-subcard yc-spacer-top" style=move || format!("background: linear-gradient(135deg, {}, {}); min-height: 92px; justify-content: center;", color_1.get(), color_2.get())>
                    <strong class="yc-serif" style="font-size:1.2rem">{move || format!("2027 · {}", year_word.get())}</strong>
                    <span class="yc-muted">{move || if display_name.get().trim().is_empty() { "Live gradient preview".to_string() } else { format!("Crafted for {}", display_name.get()) }}</span>
                </div>
            </GlassCard>
        </div>
    }
}
