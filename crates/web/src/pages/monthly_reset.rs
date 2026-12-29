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
    let (summary, set_summary) = signal(Option::<MonthlySummary>::None);

    Effect::new(move |_| {
        let mk = month_key.get();
        if auth.user_id.get().is_some()
            && yearcraft_shared::validation::validate_month_year(&mk).is_ok()
        {
            api::spawn(async move {
                if let Ok(sum) = api::get_json::<MonthlySummary>(&format!(
                    "/api/monthly-resets/summary?month_year={mk}"
                ))
                .await
                {
                    set_summary.set(Some(sum));
                }
            });
        }
    });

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
