//! Calendar page — split month grid with selected-day agenda.

use super::today_naive;
use crate::{api, components::Card, AuthState};
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use yearcraft_shared::{CalendarEvent, CreateCalendarEventRequest};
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
                }>"â† Prev"</button>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                    set_year.set(today.year()); set_month.set(today.month()); set_selected_day.set(today.day());
                }>"Today"</button>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                    if month.get() == 12 { set_month.set(1); set_year.update(|y| *y += 1); } else { set_month.update(|m| *m += 1); }
                }>"Next â†’"</button>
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
                                    }>"Ã—"</button>
                                </li>
                            </For>
                        </ul>
                    </Show>
                </div>
            </Card>
        </div>
    }
}
