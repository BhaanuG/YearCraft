//! Monthly Reset page — distraction-free guided reflection journal.

use super::{today_naive, UpsertMonthlyResetBody};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::{MonthlyReset, MonthlySummary};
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
    let ready = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let dirty = RwSignal::new(false);
    let change_month = move |next: String| {
        if next != month_key.get_untracked() && (dirty.get_untracked() || saving.get_untracked()) {
            auth.show_toast("Save your reflection before changing months.");
            return;
        }
        set_month_key.set(next);
    };
    Effect::new(move |_| {
        let selected = month_key.get();
        let entries = saved.get();
        if dirty.get_untracked() {
            return;
        }
        let existing = entries.iter().find(|e| e.month_year == selected);
        set_wins.set(existing.map(|v| v.achievements.clone()).unwrap_or_default());
        set_challenges.set(existing.map(|v| v.challenges.clone()).unwrap_or_default());
        set_lessons.set(existing.map(|v| v.lessons.clone()).unwrap_or_default());
        set_priorities.set(
            existing
                .map(|v| v.next_priorities.clone())
                .unwrap_or_default(),
        );
    });
    let (summary, set_summary) = signal(Option::<MonthlySummary>::None);
    let summary_error = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        let mk = month_key.get();
        set_summary.set(None);
        summary_error.set(None);
        if auth.user_id.get().is_some()
            && yearcraft_shared::validation::validate_month_year(&mk).is_ok()
        {
            api::spawn(async move {
                let result = api::get_json::<MonthlySummary>(&format!(
                    "/api/monthly-resets/summary?month_year={mk}"
                ))
                .await;
                if month_key.try_get_untracked().as_ref() == Some(&mk) {
                    match result {
                        Ok(sum) => set_summary.set(Some(sum)),
                        Err(e) => summary_error.set(Some(e)),
                    }
                }
            });
        }
    });

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                match api::get_json::<Vec<MonthlyReset>>("/api/monthly-resets").await {
                    Ok(list) => {
                        set_saved.set(list);
                        ready.set(true);
                    }
                    Err(e) => auth.show_toast(e),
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
            previous: saved.with(|rows| {
                rows.iter()
                    .find(|e| e.month_year == mk)
                    .map(|e| e.updated_at)
            }),
            month_year: mk,
            achievements: wins.get(),
            challenges: challenges.get(),
            lessons: lessons.get(),
            next_priorities: priorities.get(),
        };
        saving.set(true);
        api::spawn(async move {
            match api::send_json::<_, MonthlyReset>("PUT", "/api/monthly-resets", &body).await {
                Ok(entry) => {
                    dirty.set(false);
                    set_saved.update(|l| {
                        l.retain(|x| x.month_year != entry.month_year);
                        l.insert(0, entry);
                    });
                    auth.show_toast("Reflection saved.");
                }
                Err(e) => auth.show_toast(e),
            }
            saving.set(false);
        });
    };

    let picker_open = RwSignal::new(false);
    let month_names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let full_month_names = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let parse_ym = move || -> (i32, u32) {
        let s = month_key.get();
        let mut it = s.split('-');
        let y = it
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(2026);
        let m = it
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, 12);
        (y, m)
    };
    let picker_year = RwSignal::new(parse_ym().0);

    view! {
        <div class="yc-container yc-container-narrow" style="margin:0 auto">
            <header class="yc-page-head">
                <div>
                    <div class="yc-eyebrow">"Guided Reflection"</div>
                    <h1>"Monthly Reset"</h1>
                </div>
                <div class="yc-mp-wrap">
                    <button
                        type="button"
                        class="yc-mp-trigger"
                        aria-haspopup="dialog"
                        aria-expanded=move || picker_open.get().to_string()
                        on:click=move |_| {
                            picker_year.set(parse_ym().0);
                            picker_open.update(|v| *v = !*v);
                        }
                    >
                        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <rect x="3" y="4" width="18" height="18" rx="3"/>
                            <path d="M16 2v4M8 2v4M3 10h18"/>
                        </svg>
                        <span>{move || {
                            let (y, m) = parse_ym();
                            format!("{} {y}", full_month_names[(m - 1) as usize])
                        }}</span>
                        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M6 9l6 6 6-6"/>
                        </svg>
                    </button>

                    <Show when=move || picker_open.get()>
                        <div class="yc-mp-backdrop" on:click=move |_| picker_open.set(false)></div>
                        <div class="yc-mp-popover" role="dialog" aria-label="Choose month">
                            <div class="yc-mp-head">
                                <button
                                    type="button"
                                    class="yc-mp-nav"
                                    aria-label="Previous year"
                                    on:click=move |_| picker_year.update(|y| *y -= 1)
                                >"‹"</button>
                                <strong class="yc-num">{move || picker_year.get()}</strong>
                                <button
                                    type="button"
                                    class="yc-mp-nav"
                                    aria-label="Next year"
                                    on:click=move |_| picker_year.update(|y| *y += 1)
                                >"›"</button>
                            </div>
                            <div class="yc-mp-grid">
                                {month_names.into_iter().enumerate().map(|(i, label)| {
                                    let m_num = (i + 1) as u32;
                                    view! {
                                        <button
                                            type="button"
                                            class=move || {
                                                let (sel_y, sel_m) = parse_ym();
                                                if sel_y == picker_year.get() && sel_m == m_num {
                                                    "yc-mp-month active"
                                                } else {
                                                    "yc-mp-month"
                                                }
                                            }
                                            on:click=move |_| {
                                                let y = picker_year.get_untracked();
                                                change_month(format!("{y:04}-{m_num:02}"));
                                                picker_open.set(false);
                                            }
                                        >{label}</button>
                                    }
                                }).collect_view()}
                            </div>
                            <div class="yc-mp-foot">
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm yc-btn-ghost"
                                    on:click=move |_| {
                                        let now = chrono::Local::now().format("%Y-%m").to_string();
                                        change_month(now);
                                        picker_open.set(false);
                                    }
                                >"This month"</button>
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm yc-btn-ghost"
                                    on:click=move |_| picker_open.set(false)
                                >"Close"</button>
                            </div>
                        </div>
                    </Show>
                </div>
            </header>

            <Show when=move || summary_error.get().is_some()><p role="alert">{move ||summary_error.get()}</p></Show>
            <Show when=move || summary.get().is_some()>
                {move || {
                    let s = summary.get()?;
                    Some(view! {
                        <div class="yc-kpi-grid">
                            <Card class="yc-card-tight">
                                <div class="yc-eyebrow">"Tasks Done"</div>
                                <div class="yc-kpi-value">{s.tasks_completed}</div>
                            </Card>
                            <Card class="yc-card-tight">
                                <div class="yc-eyebrow">"Habit Check-ins"</div>
                                <div class="yc-kpi-value">{s.habit_checkins}</div>
                            </Card>
                            <Card class="yc-card-tight">
                                <div class="yc-eyebrow">"Moods Logged"</div>
                                <div class="yc-kpi-value">{s.moods_logged}</div>
                            </Card>
                        </div>
                    })
                }}
            </Show>

            <Card>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"01"</span>
                    <h2 class="yc-mt-1">"What went well this month?"</h2>
                    <p class="yc-subtle">"Small wins count just as much as big milestones."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." aria-label="Monthly wins" disabled=move || !ready.get()||saving.get() prop:value=wins on:input=move |ev| {dirty.set(true);set_wins.set(event_target_value(&ev))}></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"02"</span>
                    <h2 class="yc-mt-1">"What felt heavy or challenging?"</h2>
                    <p class="yc-subtle">"Name the friction without judgment."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." aria-label="Monthly challenges" disabled=move || !ready.get()||saving.get() prop:value=challenges on:input=move |ev| {dirty.set(true);set_challenges.set(event_target_value(&ev))}></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"03"</span>
                    <h2 class="yc-mt-1">"What are you taking forward?"</h2>
                    <p class="yc-subtle">"Lessons, habits, or reminders worth keeping."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." aria-label="Monthly lessons" disabled=move || !ready.get()||saving.get() prop:value=lessons on:input=move |ev| {dirty.set(true);set_lessons.set(event_target_value(&ev))}></textarea>
                </div>
                <div class="yc-prompt-block">
                    <span class="yc-prompt-num">"04"</span>
                    <h2 class="yc-mt-1">"Top priorities for next month"</h2>
                    <p class="yc-subtle">"Choose the three things that truly move the needle."</p>
                    <textarea class="yc-textarea yc-textarea-editorial yc-mt-2" rows="3" placeholder="Write freely..." aria-label="Monthly priorities" disabled=move || !ready.get()||saving.get() prop:value=priorities on:input=move |ev| {dirty.set(true);set_priorities.set(event_target_value(&ev))}></textarea>
                </div>
                <div class="yc-row yc-mt-2">
                    <button type="button" class="yc-btn yc-btn-primary" disabled=move || !ready.get()||saving.get() on:click=save_reset>"Save reflection"</button>
                </div>
            </Card>

            <Show when=move || !saved.get().is_empty()>
                <Card>
                    <h3>"Past Reflections"</h3>
                    <ul class="yc-list yc-mt-2">
                        <For each=move || saved.get() key=|e| (e.month_year.clone(),e.updated_at) let:entry>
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
