//! Calendar page — split month grid with events, task deadlines, and goal milestones agenda.

use super::{today_naive, ToggleCompletedBody};
use crate::{api, components::Card, AuthState};
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use yearcraft_shared::{CalendarEvent, CreateCalendarEventRequest, GoalItem, TaskItem};

#[component]
pub fn CalendarPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (year, set_year) = signal(today.year());
    let (month, set_month) = signal(today.month());
    let (selected_day, set_selected_day) = signal(today.day());
    let (events, set_events) = signal(Vec::<CalendarEvent>::new());
    let (tasks, set_tasks) = signal(Vec::<TaskItem>::new());
    let (goals, set_goals) = signal(Vec::<GoalItem>::new());
    let (event_input, set_event_input) = signal(String::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await
                {
                    set_events.set(list);
                }
                if let Ok(list) = api::get_json::<Vec<TaskItem>>("/api/tasks").await {
                    set_tasks.set(list);
                }
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    set_goals.set(list);
                }
            });
        } else {
            set_events.set(Vec::new());
            set_tasks.set(Vec::new());
            set_goals.set(Vec::new());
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

    let start = RwSignal::new(String::new());
    let end = RwSignal::new(String::new());
    let weeks = RwSignal::new("1".to_owned());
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
        let times = (start.get().parse().ok(), end.get().parse().ok());
        let count = weeks.get().parse().unwrap_or(0);
        api::spawn(async move {
            let body = CreateCalendarEventRequest {
                title: text,
                description: None,
                event_date: date,
                start_time: times.0,
                end_time: times.1,
                weeks: Some(count),
                category: Some("general".into()),
                color: None,
                all_day: Some(times.0.is_none() && times.1.is_none()),
            };
            match api::send_json::<_, CalendarEvent>("POST", "/api/calendar/events", &body).await {
                Ok(created) => {
                    set_events.update(|l| l.push(created));
                    if count > 1 {
                        if let Ok(list) =
                            api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await
                        {
                            set_events.set(list)
                        } else {
                            auth.show_toast("Saved. Refresh to load the series.")
                        }
                    }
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
                                let has_ev = events.get().iter().any(|ev| ev.event_date == cell_date)
                                    || tasks.get().iter().any(|t| t.due_date == Some(cell_date))
                                    || goals.get().iter().any(|g| g.target_date == Some(cell_date));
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
                    <label>"Start"<input type="time" class="yc-input" prop:value=start on:input=move |e|start.set(event_target_value(&e))/></label>
                    <label>"End"<input type="time" class="yc-input" prop:value=end on:input=move |e|end.set(event_target_value(&e))/></label>
                    <label>"Weekly occurrences"<input type="number" class="yc-input" min="1" max="52" required prop:value=weeks on:input=move |e|weeks.set(event_target_value(&e))/></label>
                    <p class="yc-subtle">"Leave both times blank for all day. An earlier end means the next day. Repeats are separate events."</p>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-sm">"Add"</button>
                </form>

                <div class="yc-mt-2">
                    <div class="yc-eyebrow">"Events"</div>
                    <Show
                        when=move || {
                            let target = selected_date();
                            events.get().iter().any(|ev| ev.event_date == target)
                        }
                        fallback=|| view! { <p class="yc-subtle yc-mt-1">"No events scheduled."</p> }
                    >
                        <ul class="yc-list yc-mt-1">
                            <For
                                each=move || {
                                    let target = selected_date();
                                    events.get().into_iter().filter(|ev| ev.event_date == target).collect::<Vec<_>>()
                                }
                                key=|ev| ev.id
                                let:ev_item
                            >
                                <li class="yc-task-row">
                                    <span>{ev_item.start_time.zip(ev_item.end_time).map(|(a,b)|format!("{}–{}{} · ",a.format("%H:%M"),b.format("%H:%M"),if b<a{" (+1 day)"}else{""}))}{ev_item.title.clone()}</span>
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

                <Show when=move || {
                    let target = selected_date();
                    tasks.get().iter().any(|t| t.due_date == Some(target))
                }>
                    <div class="yc-mt-3">
                        <div class="yc-eyebrow">"Task Deadlines"</div>
                        <ul class="yc-list yc-mt-1">
                            <For
                                each=move || {
                                    let target = selected_date();
                                    tasks.get().into_iter().filter(|t| t.due_date == Some(target)).collect::<Vec<_>>()
                                }
                                key=|t| (t.id, t.completed)
                                let:task
                            >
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
                                                    if let Ok(updated) = api::send_json::<_, TaskItem>(
                                                        "PATCH",
                                                        &format!("/api/tasks/{tid}"),
                                                        &ToggleCompletedBody { completed: next },
                                                    )
                                                    .await
                                                    {
                                                        set_tasks.update(|l| {
                                                            if let Some(x) = l.iter_mut().find(|i| i.id == tid) {
                                                                *x = updated;
                                                            }
                                                        });
                                                    }
                                                });
                                            }
                                        />
                                        <span class=move || if task.completed { "yc-done" } else { "" }>{task.title.clone()}</span>
                                    </label>
                                </li>
                            </For>
                        </ul>
                    </div>
                </Show>

                <Show when=move || {
                    let target = selected_date();
                    goals.get().iter().any(|g| g.target_date == Some(target))
                }>
                    <div class="yc-mt-3">
                        <div class="yc-eyebrow">"Goal Deadlines"</div>
                        <ul class="yc-list yc-mt-1">
                            <For
                                each=move || {
                                    let target = selected_date();
                                    goals.get().into_iter().filter(|g| g.target_date == Some(target)).collect::<Vec<_>>()
                                }
                                key=|g| g.id
                                let:goal
                            >
                                <li class="yc-task-row">
                                    <a href=format!("/Goals/{}", goal.id) class="yc-ed-row-link">{goal.title.clone()}</a>
                                    <span class="yc-badge yc-badge-accent yc-num">{format!("{}%", goal.progress)}</span>
                                </li>
                            </For>
                        </ul>
                    </div>
                </Show>
            </Card>
        </div>
    }
}
