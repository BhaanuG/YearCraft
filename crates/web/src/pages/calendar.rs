//! Calendar page — split month grid with events, task deadlines, and goal milestones agenda.

use super::{today_naive, ToggleCompletedBody};
use crate::{api, components::Card, AuthState};
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use yearcraft_shared::{
    CalendarEvent, CreateCalendarEventRequest, CreateTaskRequest, GoalItem, TaskItem,
};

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
    let (item_kind, set_item_kind) = signal("event");

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            // Fire all 3 independent fetches in parallel instead of sequentially.
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await
                {
                    set_events.set(list);
                }
            });
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<TaskItem>>("/api/tasks").await {
                    set_tasks.set(list);
                }
            });
            api::spawn(async move {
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

    let range = RwSignal::new("Week".to_string());
    let agenda = move || {
        let day = selected_date();
        let period = range.get();
        let in_range = |d: NaiveDate| match period.as_str() {
            "Day" => d == day,
            "Week" => d.iso_week() == day.iso_week(),
            "Month" => d.year() == day.year() && d.month() == day.month(),
            "Year" => d.year() == day.year(),
            _ => d >= day,
        };
        let mut rows = Vec::new();
        for e in events.get().into_iter().filter(|e| in_range(e.event_date)) {
            let time = e
                .start_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "All day".into());
            rows.push((e.event_date, e.start_time, format!("{time} · {}", e.title)));
        }
        for t in tasks.get().into_iter().filter(|t| !t.completed) {
            if let Some(d) = t.due_date.filter(|d| in_range(*d)) {
                rows.push((d, None, format!("Task · {}", t.title)))
            }
        }
        for g in goals.get().into_iter().filter(|g| g.progress < 100) {
            if let Some(d) = g.target_date.filter(|d| in_range(*d)) {
                rows.push((d, None, format!("Goal · {}", g.title)))
            }
        }
        rows.sort();
        rows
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
        let kind = item_kind.get();
        if kind == "task" {
            api::spawn(async move {
                let body = CreateTaskRequest {
                    recurrence: None,
                    title: text,
                    notes: None,
                    priority: Some(1),
                    due_date: Some(date),
                };
                match api::send_json::<_, TaskItem>("POST", "/api/tasks", &body).await {
                    Ok(created) => {
                        set_tasks.update(|l| l.insert(0, created));
                        set_event_input.set(String::new());
                        auth.show_toast("Task added to selected day.");
                    }
                    Err(e) => auth.show_toast(e),
                }
            });
            return;
        }
        let times = (start.get().parse().ok(), end.get().parse().ok());
        let count = weeks.get().parse().unwrap_or(1);
        let category = if kind == "reminder" {
            "reminder"
        } else {
            "general"
        };
        api::spawn(async move {
            let body = CreateCalendarEventRequest {
                title: text,
                description: None,
                event_date: date,
                start_time: times.0,
                end_time: if kind == "reminder" { None } else { times.1 },
                weeks: Some(if kind == "reminder" { 1 } else { count }),
                category: Some(category.into()),
                color: None,
                all_day: Some(times.0.is_none() && (kind == "reminder" || times.1.is_none())),
            };
            match api::send_json::<_, CalendarEvent>("POST", "/api/calendar/events", &body).await {
                Ok(created) => {
                    set_events.update(|l| l.push(created));
                    if kind != "reminder" && count > 1 {
                        if let Ok(list) =
                            api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await
                        {
                            set_events.set(list)
                        } else {
                            auth.show_toast("Saved. Refresh to load the series.")
                        }
                    }
                    set_event_input.set(String::new());
                    auth.show_toast(if kind == "reminder" {
                        "Reminder added."
                    } else {
                        "Event added."
                    });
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

        <details>
        <summary>"Agenda"</summary>
        <label>"Show from selected date"<select class="yc-select" on:change=move |ev|range.set(event_target_value(&ev))>
        {["Day","Week","Month","Year","Upcoming"].into_iter().map(|name|view!{<option value=name selected=name=="Week">{name}</option>}).collect_view()}</select></label>
        <p class="yc-subtle">"Choose an entry to open its day. Week runs Monday to Sunday."</p>
        {move ||{
          let entries=agenda();
          if entries.is_empty(){return view!{<p>"No events or open deadlines in this period."</p>}.into_any()}
          view!{<ul class="yc-list">{entries.into_iter().map(|(date,_,title)|view!{
           <li><button class="yc-btn" on:click=move |_|{set_year.set(date.year());set_month.set(date.month());set_selected_day.set(date.day());}>{date.to_string()}" · "{title}</button></li>
          }).collect_view()}</ul>}.into_any()
        }}
        </details>
        <details>
        <summary>"Export events"</summary>
        <p>"Includes saved events and reminders. Times follow the importing calendar’s local clock. Task and goal deadlines stay in YearCraft."</p>
        <Show when=api::local_mode fallback=||view!{<a href="/api/calendar/export.ics" download="yearcraft.ics" rel="external">"Download calendar (.ics)"</a>}>
          <button type="button" class="yc-btn" on:click=move |_| {
            #[cfg(feature="hydrate")]
            api::spawn(async move {
                match api::get_json::<String>("/api/calendar/export.ics").await{
                    Ok(text)=>crate::vault_store::download_calendar(&text,true),
                    Err(e)=>auth.show_toast(e)
                }
            })
          }>"Download calendar (.ics)"</button>
        </Show>
        </details>
        <CalendarImport set_events/>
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
                                    <button type="button" class=cls aria-label=cell_date.to_string() aria-pressed=(d==selected_day.get()).to_string() on:click=move |_| set_selected_day.set(d)>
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
                <div class="yc-seg yc-mt-2" role="tablist" aria-label="Item type">
                    <button
                        type="button"
                        role="tab"
                        class=move || if item_kind.get() == "event" { "yc-seg-btn active" } else { "yc-seg-btn" }
                        on:click=move |_| set_item_kind.set("event")
                    >"Add Event"</button>
                    <button
                        type="button"
                        role="tab"
                        class=move || if item_kind.get() == "reminder" { "yc-seg-btn active" } else { "yc-seg-btn" }
                        on:click=move |_| set_item_kind.set("reminder")
                    >"Add Reminder"</button>
                    <button
                        type="button"
                        role="tab"
                        class=move || if item_kind.get() == "task" { "yc-seg-btn active" } else { "yc-seg-btn" }
                        on:click=move |_| set_item_kind.set("task")
                    >"Add Task"</button>
                </div>
                <form class="yc-stack yc-mt-2" style="gap:8px" on:submit=add_event>
                    <input
                        type="text"
                        class="yc-input"
                        placeholder=move || match item_kind.get() {
                            "reminder" => "What should I remind you about?",
                            "task" => "Task title for this day...",
                            _ => "Event title...",
                        }
                        prop:value=event_input
                        on:input=move |ev| set_event_input.set(event_target_value(&ev))
                    />
                    <Show when=move || item_kind.get() != "task">
                        <div class="yc-row">
                            <label class="yc-field" style="flex:1;min-width:110px">
                                <span class="yc-eyebrow">{move || if item_kind.get() == "reminder" { "Time (optional)" } else { "Start" }}</span>
                                <input type="time" class="yc-input" prop:value=start on:input=move |e| start.set(event_target_value(&e))/>
                            </label>
                            <Show when=move || item_kind.get() == "event">
                                <label class="yc-field" style="flex:1;min-width:110px">
                                    <span class="yc-eyebrow">"End"</span>
                                    <input type="time" class="yc-input" prop:value=end on:input=move |e| end.set(event_target_value(&e))/>
                                </label>
                                <label class="yc-field" style="width:92px">
                                    <span class="yc-eyebrow">"Weeks"</span>
                                    <input type="number" class="yc-input" min="1" max="52" required prop:value=weeks on:input=move |e| weeks.set(event_target_value(&e))/>
                                </label>
                            </Show>
                        </div>
                        <p class="yc-subtle">"Leave times blank for all day. Weekly repeats create separate events."</p>
                    </Show>
                    <div>
                        <button type="submit" class="yc-btn yc-btn-primary yc-btn-sm">
                            {move || match item_kind.get() {
                                "reminder" => "Save reminder",
                                "task" => "Save task",
                                _ => "Save event",
                            }}
                        </button>
                    </div>
                </form>

                <div class="yc-mt-3">
                    <div class="yc-eyebrow">"Events & Reminders"</div>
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
                                    <div class="yc-row" style="gap:8px;min-width:0">
                                        {if ev_item.category == "reminder" {
                                            view! { <span class="yc-badge">"Reminder"</span> }.into_any()
                                        } else {
                                            view! { <span></span> }.into_any()
                                        }}
                                        <span>{ev_item.start_time.zip(ev_item.end_time).map(|(a,b)|format!("{}–{}{} · ",a.format("%H:%M"),b.format("%H:%M"),if b<a{" (+1 day)"}else{""})).or_else(|| ev_item.start_time.map(|a| format!("{} · ", a.format("%H:%M"))))}{ev_item.title.clone()}</span>
                                    </div>
                                    <MoveEvent item=ev_item.clone() events set_events/>
                                    <button type="button" class="yc-icon-btn" aria-label=format!("Delete {}",ev_item.title) on:click=move |_| {
                                        let eid = ev_item.id;
                                        api::spawn(async move {
                                            if api::send_empty("DELETE", &format!("/api/calendar/events/{eid}")).await.is_ok() {
                                                set_events.update(|l| l.retain(|x| x.id != eid));
                                            }else{auth.show_toast("Could not delete this event. Reload to check.")}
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
                                                        if updated.recurrence.is_some() && updated.completed {
                                                            match api::get_json::<Vec<TaskItem>>("/api/tasks").await{
                                                              Ok(rows)=>set_tasks.set(rows),
                                                              Err(e)=>auth.show_toast(e),
                                                            }
                                                            return;
                                                        }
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

#[component]
fn CalendarImport(set_events: WriteSignal<Vec<CalendarEvent>>) -> impl IntoView {
    use yearcraft_shared::calendar_import::parse_in;
    #[cfg(feature = "hydrate")]
    let env = expect_context::<crate::environment::EnvironmentContext>();
    let zone = RwSignal::new(String::new());
    let source = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let read = move |_ev: leptos::ev::Event| {
        #[cfg(feature = "hydrate")]
        {
            use wasm_bindgen::JsCast;
            source.set(String::new());
            message.set(String::new());
            let Some(file) = _ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.files())
                .and_then(|f| f.get(0))
            else {
                return;
            };
            if file.size() > 262144.0 {
                message.set("Choose a file up to 256 KiB.".into());
                return;
            }
            busy.set(true);
            wasm_bindgen_futures::spawn_local(async move {
                match wasm_bindgen_futures::JsFuture::from(file.text())
                    .await
                    .ok()
                    .and_then(|v| v.as_string())
                {
                    Some(s) if !s.is_empty() && !s.contains('�') => {
                        if zone.get_untracked().is_empty() {
                            zone.set(env.prefs.get_untracked().timezone)
                        }
                        source.set(s)
                    }
                    _ => message.set("Cannot read this file. Choose a UTF-8 calendar.".into()),
                }
                busy.set(false)
            });
        }
    };
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let raw = serde_json::json!({"file":source.get_untracked(),"zone":zone.get_untracked()});
        api::spawn(async move {
            match api::send_json::<_, u64>("POST", "/api/calendar/import", &raw).await {
                Ok(n) => {
                    source.set(String::new());
                    match api::get_json::<Vec<CalendarEvent>>("/api/calendar/events").await {
                        Ok(list) => {
                            set_events.set(list);
                            message.set(format!("Events added: {n}. Existing IDs were skipped."))
                        }
                        Err(_) => message.set(format!(
                            "Events added: {n}. Reload to refresh your calendar."
                        )),
                    }
                }
                Err(e) => message.set(e),
            }
            busy.set(false)
        });
    };
    view! {<details><summary>"Import calendar (.ics)"</summary>
    <p>"Choose up to 200 single-day dates or local events under 24 hours. Daily or weekly repeats require COUNT and become separate events. UTC and IANA times convert once to the zone below. Local times stay unchanged. Alarms and embedded zone definitions are unsupported. Review before saving. Existing event IDs are skipped."</p>
    <label>"Convert to time zone"<input class="yc-input" disabled=busy placeholder="Asia/Kolkata" bind:value=zone/></label>
    <label>"Calendar file"<input type="file" accept=".ics,text/calendar" disabled=busy on:change=read/></label>
    <p role="status">{message}</p>
    {move ||source.with(|s|{
    if s.is_empty(){return ().into_any()}
    match parse_in(s,&zone.get()){
    Err(err)=>view!{<p role="alert">{err}</p>}.into_any(),
    Ok(rows)=>view!{<ol>{rows.into_iter().map(|e|{
    let time=match e.times{
    None=>"All day".into(),
    Some((start,None))=>start.to_string(),
    Some((start,Some(end)))=>format!("{start} – {end}{}",if end<start{" (next day)"}else{""})
    };
    view!{<li>{format!("{} · {time} · {} · {}",e.date,e.title,e.category)}<p>{e.description}</p></li>}
    }).collect_view()}</ol>
    <button class="yc-btn" disabled=busy on:click=save>"Import new events"</button>}.into_any()
    }
    })}
    </details>}
}

#[component]
fn MoveEvent(
    item: CalendarEvent,
    events: ReadSignal<Vec<CalendarEvent>>,
    set_events: WriteSignal<Vec<CalendarEvent>>,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let id = item.id;
    let before = item.event_date;
    let next = RwSignal::new(before.to_string());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Ok(day) = next.get().parse::<NaiveDate>() else {
            error.set("Choose a valid date.".into());
            return;
        };
        if busy.get_untracked() || day == before {
            return;
        }
        busy.set(true);
        api::spawn(async move {
            let request = (before, day);
            match api::send_json::<_, bool>(
                "PATCH",
                &format!("/api/calendar/events/{id}"),
                &request,
            )
            .await
            {
                Ok(true) => {
                    auth.show_toast(format!("Moved to {day}."));
                    set_events.update(|items| {
                        if let Some(e) = items.iter_mut().find(|e| e.id == id) {
                            e.event_date = day;
                        }
                        items.sort_by_key(|e| (e.event_date, e.start_time));
                    })
                }
                other => {
                    error.set(
                        other
                            .err()
                            .unwrap_or_else(|| "Reload to check the move.".into()),
                    );
                    busy.set(false)
                }
            }
        })
    };
    view! {<details><summary>{format!("Move {}",item.title)}</summary>
    <form on:submit=submit><label>"Move to date"<input type="date" class="yc-input" required disabled=busy bind:value=next/></label>
    <p>"Only this event moves. Times, task deadlines and other occurrences stay unchanged."</p>
    {move ||next.get().parse::<NaiveDate>().ok().filter(|d|*d!=before).map(|day|{
    let count=events.with(|list|list.iter().filter(|e|e.id!=id&&e.event_date==day).count());
    view!{<p role="status">{format!("{before} → {day} · {count} other entries on that date")}</p>
    <button class="yc-btn" disabled=busy>"Confirm date change"</button>}
    })}
    <p role="alert">{error}</p></form></details>}
}
