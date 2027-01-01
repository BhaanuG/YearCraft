//! Today page — asymmetric editorial daily planner.

use super::{today_naive, CreatedId, MountainJourney, ToggleCompletedBody};
use crate::{api, components::Card, environment::EnvironmentContext, AuthState};
use chrono::Datelike;
use leptos::prelude::*;
use yearcraft_shared::{
    CreateHabitRequest, DailyMood, HabitItem, HealthLog, MoodLevel, TaskItem, ToggleHabitRequest,
    UpsertMoodRequest,
};
#[component]
pub fn TodayPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let env_ctx = expect_context::<EnvironmentContext>();
    let today = today_naive();
    let date_label = today.format("%A, %d %B %Y").to_string();

    let (tasks, set_tasks) = signal(Vec::<TaskItem>::new());
    let task_failure = RwSignal::new(None::<String>);
    let filter = RwSignal::new("All".to_string());
    let sort = RwSignal::new("Recent".to_string());
    let query = RwSignal::new(String::new());
    let inbox = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let pending = RwSignal::new(None::<uuid::Uuid>);
    let reload = move || {
        api::spawn(async move {
            match api::get_json::<Vec<TaskItem>>("/api/tasks").await {
                Ok(rows) => {
                    task_failure.set(None);
                    set_tasks.set(rows)
                }
                Err(e) => task_failure.set(Some(e)),
            }
        })
    };
    let visible = move || {
        let term = query.get().trim().to_lowercase();
        let state = filter.get();
        let mut list = tasks.get();
        list.retain(|t| {
            (term.is_empty()
                || t.title.to_lowercase().contains(&term)
                || t.category.to_lowercase().contains(&term)
                || t.tags
                    .iter()
                    .any(|tag| format!("#{tag}").to_lowercase().contains(&term))
                || t.notes
                    .as_ref()
                    .is_some_and(|n| n.to_lowercase().contains(&term)))
                && match state.as_str() {
                    "Completed" => t.completed,
                    "Open" => !t.completed,
                    "Inbox" => !t.completed && t.due_date.is_none(),
                    "Today" => !t.completed && t.due_date == Some(today),
                    "Upcoming" => !t.completed && t.due_date.is_some_and(|d| d > today),
                    "Overdue" => !t.completed && t.due_date.is_some_and(|d| d < today),
                    _ => true,
                }
        });
        match sort.get().as_str() {
            "Due date" => list.sort_by_key(|t| (t.due_date.is_none(), t.due_date)),
            "Priority" => list.sort_by_key(|t| std::cmp::Reverse(t.priority)),
            "Completion" => list.sort_by_key(|t| std::cmp::Reverse(t.completed_at)),
            _ => list.sort_by_key(|t| std::cmp::Reverse(t.created_at)),
        }
        list
    };
    let plan = RwSignal::new(None::<yearcraft_shared::PlanningData>);
    let start = RwSignal::new("09:00".to_string());
    let end = RwSignal::new("17:00".to_string());
    let weekdays = RwSignal::new("12345".to_string());
    let pause = RwSignal::new("10".to_string());
    let load_plan = move || {
        api::spawn(async move {
            if let Ok(data) = api::get_json::<yearcraft_shared::PlanningData>("/api/planning").await
            {
                if let Some(h) = &data.hours {
                    start.set(h.starts.format("%H:%M").to_string());
                    end.set(h.ends.format("%H:%M").to_string());
                    weekdays.set(h.weekdays.clone());
                    pause.set(h.pause.to_string());
                }
                plan.set(Some(data));
            } else {
                auth.show_toast("Planning details unavailable.")
            }
        })
    };
    let plan_busy = RwSignal::new(false);
    let template_source = RwSignal::new(String::new());
    let save_plan = move |change: yearcraft_shared::PlanningChange| {
        if plan_busy.get_untracked() {
            auth.show_toast("Please wait for the current save.");
            return;
        }
        plan_busy.set(true);
        api::spawn(async move {
            let result =
                api::send_json::<_, serde_json::Value>("PUT", "/api/planning", &change).await;
            plan_busy.set(false);
            match result {
                Ok(_) => {
                    load_plan();
                    reload();
                    auth.show_toast("Plan saved. Review your next block in Insights.")
                }
                Err(e) => auth.show_toast(e),
            }
        })
    };
    let (task_input, set_task_input) = signal(String::new());
    let (habits, set_habits) = signal(Vec::<HabitItem>::new());
    let (habit_input, set_habit_input) = signal(String::new());
    let (habit_filter, set_habit_filter) = signal("all");
    let (selected_mood, set_selected_mood) = signal(Option::<MoodLevel>::None);
    let (water, set_water) = signal(0i16);
    // Live digital clock with seconds (tabular numerals, updates every second in browser).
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

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            load_plan();
            // Fire all 5 independent requests in parallel instead of sequentially.
            reload();
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await
                {
                    set_habits.set(list);
                }
            });
            api::spawn(async move {
                if let Ok(moods) =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={}", today.year()))
                        .await
                {
                    if let Some(m) = moods.into_iter().find(|x| x.logged_on == today) {
                        set_selected_mood.set(Some(m.mood));
                    }
                }
            });
            api::spawn(async move {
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
        }
    });

    let done_habits = move || habits.get().iter().filter(|h| h.completed_today).count();
    let total_habits = move || {
        habits.with(|rows| {
            rows.iter()
                .filter(|h| h.completed_today || h.needs_checkin())
                .count()
        })
    };
    let updating = RwSignal::new(false);
    let checkin = move |id: uuid::Uuid,
                        completed: bool,
                        skipped: bool,
                        measurement: Option<(i32, i32, String)>| {
        if updating.get_untracked() {
            return;
        }
        updating.set(true);
        api::spawn(async move {
            let body = ToggleHabitRequest {
                quantity: measurement.as_ref().map(|m| m.0),
                expected_target: measurement.as_ref().map(|m| m.1),
                expected_unit: measurement.map(|m| m.2),
                logged_on: today,
                completed,
                skipped,
            };
            if let Err(e) = api::send_json::<_, serde_json::Value>(
                "PUT",
                &format!("/api/habits/{id}/toggle"),
                &body,
            )
            .await
            {
                auth.show_toast(e)
            }
            match api::get_json::<Vec<HabitItem>>(&format!("/api/habits?date={today}")).await {
                Ok(rows) => set_habits.set(rows),
                Err(e) => auth.show_toast(e),
            }
            updating.set(false)
        })
    };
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
        if saving.get_untracked() {
            return;
        }
        saving.set(true);
        let body = yearcraft_shared::nlp::capture_task(&text, today, inbox.get());
        api::spawn(async move {
            match api::send_json::<_, TaskItem>("POST", "/api/tasks", &body).await {
                Ok(t) => {
                    set_tasks.update(|l| l.insert(0, t));
                    load_plan();
                    set_task_input.set(String::new());
                    filter.set("All".into());
                    query.set(String::new());
                    if let Some(due) = body.due_date {
                        auth.show_toast(format!("Scheduled for {due}."));
                    }
                }
                Err(e) => auth.show_toast(e),
            }
            saving.set(false);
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
        let max_g = auth
            .targets
            .get_untracked()
            .water_target_glasses
            .clamp(1, 30);
        let v = val.clamp(0, max_g);
        set_water.set(v);
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        api::spawn(async move {
            #[derive(serde::Serialize)]
            struct WaterBody {
                logged_on: chrono::NaiveDate,
                water_glasses: i16,
            }
            let body = WaterBody {
                logged_on: today,
                water_glasses: v,
            };
            if let Err(e) =
                api::send_json::<_, HealthLog>("PUT", "/api/health-logs/water", &body).await
            {
                auth.show_toast(e);
            }
        });
    };

    view! {
           <header class="yc-page-head">
               <div>
                   <div class="yc-eyebrow">{date_label}</div>
                   <h1>{move || {
                       let greet = env_ctx.state.get().phase.greeting();
                       let n = auth.display_name.get();
                       if n.trim().is_empty() { greet.to_string() } else { format!("{greet}, {}", n.trim()) }
                   }}</h1>
               </div>
               <div class="yc-row">
                   <Show when=move || env_ctx.weather.get().is_some()>
                       {move || env_ctx.weather.get().map(|w| view! {
                           <span class="yc-badge yc-num">
                               {format!("{:.0}°C · {}{}", w.temperature_c, w.condition.label(), if w.is_stale { " (cached)" } else { "" })}
                           </span>
                       })}
                   </Show>
                   <span class="yc-clock yc-num" aria-live="off" aria-label="Current time">{clock_time}</span>
                   <span class="yc-badge yc-badge-accent yc-num">{move || if total_habits()==0{"No habits due".to_owned()}else{format!("{}% habits today", habit_pct())}}</span>
               </div>
           </header>

           <div class="yc-today-grid">
               <div class="yc-stack" style="gap:20px">
                   <Card>
                       <div class="yc-card-head">
                           <h2>"Focus & Tasks"</h2>
                           <span class="yc-subtle yc-num">{move || format!("{} items", tasks.get().len())}</span>
                       </div>
                       <details class="yc-mt-2">
                         <summary>"Working hours & estimates"</summary>
                         <p class="yc-muted">"Save your availability to enable time planning. Use weekday numbers 1 (Monday) to 7 (Sunday). An earlier end means overnight. Times use your saved timezone."</p>
                         <form class="yc-inline-form" on:submit=move |ev:leptos::ev::SubmitEvent|{
                           ev.prevent_default();
                           let (Ok(starts),Ok(ends),Ok(rest))=(start.get().parse(),end.get().parse(),pause.get().parse()) else{auth.show_toast("Check the times and break length.");return};
                           save_plan(yearcraft_shared::PlanningChange::Hours(yearcraft_shared::Hours{starts,ends,pause:rest,weekdays:weekdays.get()}));
                         }>
                           <label>"Start"<input class="yc-input" type="time" required prop:value=start on:input=move|e|start.set(event_target_value(&e))/></label>
                           <label>"End"<input class="yc-input" type="time" required prop:value=end on:input=move|e|end.set(event_target_value(&e))/></label>
                           <label>"Weekdays"<input class="yc-input" required pattern="[1-7]{1,7}" prop:value=weekdays on:input=move|e|weekdays.set(event_target_value(&e))/></label>
                           <label>"Break minutes"<input class="yc-input" type="number" required min="1" max="60" prop:value=pause on:input=move|e|pause.set(event_target_value(&e))/></label>
                           <button class="yc-btn yc-btn-primary" disabled=move ||plan.get().is_none()>"Save hours"</button>
                         </form>
                         <Show when=move ||plan.get().is_some_and(|d|d.hours.is_some())>
                           <button class="yc-btn" on:click=move |_|save_plan(yearcraft_shared::PlanningChange::Disable)>"Remove availability"</button>
                         </Show>
                         <a class="yc-btn" href="/Insights.rs">"Review suggested blocks"</a>
                         <p class="yc-subtle">"Enter total effort including recorded focus. Leave blank to use comparable history when available."</p>
                         <For each=move ||plan.get().map(|p|p.tasks).unwrap_or_default() key=|t|(t.id,t.estimate_minutes,t.priority,t.due_date,t.prerequisite) let:t>
                          {let id=t.id;
                           let minutes=RwSignal::new(t.estimate_minutes.map(|n|n.to_string()).unwrap_or_default());
                           let due=RwSignal::new(t.due_date.map(|d|d.to_string()).unwrap_or_default());
                           let dependency=RwSignal::new(t.prerequisite.map(|d|d.to_string()).unwrap_or_default());
                           let priority=RwSignal::new(t.priority.to_string());
                           view!{
                            <details class="yc-mt-2">
                              <summary>{move ||tasks.get().iter().find(|x|x.id==id).map(|x|x.title.clone())}</summary>
                              <form class="yc-inline-form" on:submit=move |e:leptos::ev::SubmitEvent|{
                                  e.prevent_default();
                                  save_plan(yearcraft_shared::PlanningChange::Task(yearcraft_shared::TaskPlan{id,estimate_minutes:minutes.get().parse().ok(),due_date:due.get().parse().ok(),prerequisite:dependency.get().parse().ok(),priority:priority.get().parse().unwrap_or(1)}));
                              }>
                               <label>"Total minutes"<input type="number" min="1" max="43200" class="yc-input" prop:value=minutes on:input=move|e|minutes.set(event_target_value(&e))/></label>
                               <label>"Due date"<input type="date" class="yc-input" prop:value=due on:input=move|e|due.set(event_target_value(&e))/></label>
                               <label>"Priority"<select class="yc-select" prop:value=priority on:change=move|e|priority.set(event_target_value(&e))>
                                 <option value="0">"Low"</option><option value="1">"Normal"</option><option value="2">"High"</option>
                               </select></label>
                               <label>"Requires"<select class="yc-select" on:change=move|e|dependency.set(event_target_value(&e))>
                                 <option value="">"None"</option>
                                 {move ||tasks.get().into_iter().filter(|x|x.id!=id).map(|x|view!{<option value=x.id.to_string() selected=t.prerequisite==Some(x.id)>{x.title}</option>}).collect_view()}
                               </select></label>
                               <button class="yc-btn">"Save estimate"</button>
                              </form>
                            </details>
                           }}
                         </For>
                       </details>
                       <form class="yc-inline-form" on:submit=add_task>
                           {move ||task_failure.get().map(|error|view!{<p role="alert">{error}<button type="button" on:click=move |_|reload()>"Retry"</button></p>})}
                           <input aria-label="New task" maxlength="280" required disabled=move ||saving.get()||task_failure.get().is_some() type="text" class="yc-input" placeholder="Add a task (e.g. 'Call mom tomorrow' or 'Pay rent last day of month')..." prop:value=task_input on:input=move |ev| set_task_input.set(event_target_value(&ev))/>
                           <button disabled=saving type="submit" class="yc-btn yc-btn-primary">"Add task"</button>
                       </form>
                       <label><input type="checkbox" bind:checked=inbox/>" Use Inbox for tasks without a date"</label>
                       <p class="yc-subtle" aria-live="polite">{move ||{
                         let parsed=yearcraft_shared::nlp::parse_task_input(&task_input.get(),today);
                         parsed.recurrence.map(|r|format!("Repeats {} from {}. Completing it adds the next occurrence. Reopening keeps that occurrence.",r.replace(':'," "),parsed.due_date.unwrap_or(today)))
                       }}</p>
                       <div class="yc-inline-form">
                       <input type="search" class="yc-input" placeholder="Find a task or #tag" aria-label="Find tasks" bind:value=query/>
                       <select class="yc-select" aria-label="Task view" prop:value=filter on:change=move |e|filter.set(event_target_value(&e))>
                       {["All","Open","Inbox","Today","Upcoming","Overdue","Completed"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select>
                       <select class="yc-select" aria-label="Sort tasks" on:change=move |e|sort.set(event_target_value(&e))>
                       {["Recent","Due date","Priority","Completion"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select>
                       </div>
                       {move ||(visible().is_empty()&&!tasks.get().is_empty()).then_some("No matching tasks. Try another view.")}
                       <details><summary>"Task templates"</summary>
                       <p>"Save one template per title, with notes, tags, priority, category and estimate. Copies start in Inbox with no links or repeat schedule."</p>
                       <label>"Template source"<select class="yc-select" on:change=move |e|template_source.set(event_target_value(&e))>
                       <option value="">"Choose a task"</option>
                       <For each=move ||tasks.get() key=|t|t.id let:t><option value=t.id.to_string()>{t.title}</option></For>
                       </select></label>
                       <button class="yc-btn" disabled=move ||plan_busy.get()||template_source.get().is_empty() on:click=move |_|if let Ok(id)=template_source.get().parse(){save_plan(yearcraft_shared::PlanningChange::SaveTemplate(id))}>"Save template"</button>
                       {move ||plan.get().map(|data|data.templates.into_iter().map(|(id,title)|view!{
                         <div>{title}
                         <button class="yc-btn" disabled=plan_busy on:click=move |_|save_plan(yearcraft_shared::PlanningChange::UseTemplate(id))>"Copy to Inbox"</button>
                         <details><summary>"Remove template"</summary><button class="yc-btn" disabled=plan_busy on:click=move |_|save_plan(yearcraft_shared::PlanningChange::DeleteTemplate(id))>"Confirm removal"</button></details></div>
                       }).collect_view())}
                       </details>
                       <OrganizeTasks tasks reload=Callback::new(move |_:()|{reload();load_plan()})/>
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
                                   <For each=visible key=|t| (t.id,t.completed,t.priority,t.due_date,t.title.clone(),t.parent_id,t.category.clone(),t.tags.clone(),t.focus_minutes) let:task>
                                       {let tid=task.id;
                                       let label=if task.completed{task.completed_at.map(|v|format!("Done {}",v.with_timezone(&chrono::Local).date_naive())).unwrap_or_else(||"Done".into())}else{task.due_date.map(|v|v.to_string()).unwrap_or_else(||"Inbox".into())};
                                       let repeat=task.recurrence.clone().unwrap_or_default().replace('_'," ");
                                       let parent=task.parent_id;
                                       let mut meta=task.tags.iter().map(|s|format!("#{s}")).collect::<Vec<_>>();
                                       if !task.category.is_empty(){meta.insert(0,task.category.clone());}
                                       if task.focus_minutes>0{meta.push(format!("{} min focused",task.focus_minutes));}
                                       view!{
                                       <li class="yc-task-row">
                                           <label class="yc-check-label">
                                               <input
                                                   type="checkbox"
                                                   class="yc-checkbox"
                                                   aria-label=task.title.clone()
                                                   prop:checked=task.completed
                                                   on:change=move |_| {
                                                       let tid = task.id;
                                                       let next = !task.completed;
                                                       api::spawn(async move {
                                                           if let Ok(updated) = api::send_json::<_, TaskItem>("PATCH", &format!("/api/tasks/{tid}"), &ToggleCompletedBody { completed: next }).await {
                                                               set_tasks.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == tid) { *x = updated; } });load_plan();reload();
                                                           }else{auth.show_toast("Could not update task. Reloading saved progress.");reload();}
                                                       });
                                                   }
                                               />
                                               <span class=if task.completed { "yc-done" } else { "" }>{move ||parent.and_then(|id|tasks.with(|rows|rows.iter().find(|r|r.id==id).map(|r|format!("{} › ",r.title))))}{task.title.clone()}<small style="display:block">{meta.join(" ")}" "{format!("{label} · {} {repeat}",match task.priority{0=>"Low",2=>"High",_=>"Normal"})}</small></span>
                                           </label>
                                           {move ||if pending.get()==Some(tid){view!{<div>
                                           <button class="yc-btn" on:click=move |_|pending.set(None)>"Undo"</button>
                                           <button type="button" class="yc-btn" on:click=move |_| {
                                               api::spawn(async move {
                                                   if api::send_empty("DELETE", &format!("/api/tasks/{tid}")).await.is_ok() {
                                                       set_tasks.update(|l| l.retain(|x| x.id != tid));load_plan();pending.set(None);
                                                   }else{auth.show_toast("Could not delete task.")}
                                               });
                                           }>"Delete permanently"</button></div>}.into_any()}else{view!{
                                           <button class="yc-icon-btn" aria-label="Delete task" on:click=move |_|pending.set(Some(tid))>"×"</button>}.into_any()}}
                                       </li>}}
                                   </For>
                               </ul>
                           </Show>
                       </div>
                   </Card>

               <super::journal::Journal/>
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
                                       habits.get().into_iter().filter(|h| f == "all" || h.needs_checkin()).collect::<Vec<_>>()
                                   }
                                   key=|h| (h.id,h.completed_today,h.skipped_today,h.target_per_week,h.routine.clone(),h.weekdays.clone(),h.sort_order,h.quantity_target,h.unit.clone(),h.quantity)
                                   let:habit
                               >
                                   <li class="yc-task-row">
                                       <label class="yc-check-label">
                                           <input type="checkbox" class="yc-checkbox" disabled=move ||updating.get()||habit.quantity_target.is_some()||habit.quantity.is_some() prop:checked=habit.completed_today on:change=move |_|checkin(habit.id,!habit.completed_today,false,None)/>
                                           <span class=if habit.completed_today { "yc-done" } else { "" }>{habit.name.clone()}</span>
                                       </label>
                                       <div class="yc-row" style="gap:6px">
                                           {(!habit.completed_today).then(||view!{<button class="yc-btn yc-btn-sm" disabled=updating on:click=move |_|checkin(habit.id,false,!habit.skipped_today,None)>{if habit.skipped_today{"Undo skip"}else{"Skip today"}}</button>})}
                                           {habit.recorded_target.or(habit.quantity_target).map(|target|{
    let unit=habit.recorded_unit.clone().or(habit.unit.clone()).unwrap_or_default();
    let caption=format!("{} / {} {}",habit.quantity.unwrap_or(0),target,unit);
    let total=RwSignal::new(habit.quantity.map(|q|q.to_string()).unwrap_or_default());
    let changed=habit.quantity_target!=Some(target)||habit.unit.as_ref()!=Some(&unit);
    view!{<details><summary>{caption}</summary>
    {if changed{view!{<p>"Today retains the original target. The new plan applies from tomorrow."</p>}.into_any()}else{
    view!{<form on:submit=move |ev|{ev.prevent_default();if let Ok(v)=total.get().parse(){checkin(habit.id,false,false,Some((v,target,unit.clone())))}}>
    <label>"Today's total"<input type="number" class="yc-input" min="0" max="1000000" required bind:value=total/></label>
    <button class="yc-btn" disabled=updating>"Save total"</button></form>}.into_any()}}
    </details>}
    })}
    <Routine habit=habit.clone() set_habits updating/>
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
                           <span class="yc-subtle yc-num">{move || format!("{} / {} glasses", water.get(), auth.targets.get().water_target_glasses)}</span>
                       </div>
                       <div class="yc-water-glasses">
                           {move || {
                               let target = auth.targets.get().water_target_glasses.clamp(1, 30);
                               (1..=target).map(|n| {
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
                               }).collect_view()
                           }}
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

#[component]
fn OrganizeTasks(tasks: ReadSignal<Vec<TaskItem>>, reload: Callback<()>) -> impl IntoView {
    use yearcraft_shared::{PlanningChange, TaskEdit};
    let selected = RwSignal::new(Vec::<uuid::Uuid>::new());
    let field = RwSignal::new("Category".to_owned());
    let value = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let ids = selected.get_untracked();
        if busy.get_untracked() || ids.is_empty() {
            return;
        }
        let v = value.get_untracked();
        let edit = match field.get_untracked().as_str() {
            "Parent" => TaskEdit::Parent(v.parse().ok()),
            "Priority" => TaskEdit::Priority(v.parse().unwrap_or(1)),
            "Tags" => TaskEdit::Tags(
                v.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            "Stop repeating" => TaskEdit::StopRepeating,
            _ => TaskEdit::Category(v),
        };
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>(
                "PUT",
                "/api/planning",
                &PlanningChange::Organize { ids, edit },
            )
            .await
            {
                Ok(_) => {
                    message.set("Tasks updated.".into());
                    selected.set(Vec::new());
                    reload.run(());
                }
                Err(e) => message.set(e),
            }
            busy.set(false);
        })
    };
    view! {
    <details><summary>"Organize tasks"</summary>
    <p>"Choose up to 100 tasks. Only the selected field changes. Parent links group work without changing completion."</p>
    <form on:submit=submit><fieldset disabled=busy>
    <legend>{move ||format!("{} selected",selected.with(Vec::len))}</legend>
    <div style="max-height:14rem;overflow:auto">
    <For each=move ||tasks.get() key=|t|(t.id,t.title.clone(),t.completed) let:t>
    <label style="display:block"><input type="checkbox" aria-label=format!("Select {}",t.title)
    prop:checked=move ||selected.with(|s|s.contains(&t.id))
    on:change=move |_|{message.set(String::new());selected.update(|s|if s.contains(&t.id){s.retain(|id|*id!=t.id)}else{s.push(t.id)})}/>
    {t.title}{if t.completed{" · Done"}else{""}}</label>
    </For>
    </div>
    <label>"Change field"<select class="yc-select" on:change=move |e|{field.set(event_target_value(&e));value.set(String::new());message.set(String::new())}>
    {["Category","Tags","Parent","Priority","Stop repeating"].into_iter().map(|v|view!{<option>{v}</option>}).collect_view()}</select></label>
    {move ||match field.get().as_str(){
    "Parent"=>view!{<label>"Parent task"<select class="yc-select" on:change=move |e|value.set(event_target_value(&e))>
    <option value="">"No parent"</option>{move ||tasks.get().into_iter().map(|t|view!{<option value=t.id.to_string()>{t.title}</option>}).collect_view()}</select></label>}.into_any(),
    "Priority"=>view!{<label>"New priority"<select class="yc-select" on:change=move |e|value.set(event_target_value(&e))><option value="1">"Normal"</option><option value="2">"High"</option><option value="0">"Low"</option></select></label>}.into_any(),
    "Stop repeating"=>view!{<p>"Select open occurrences only. Future completions will no longer add tasks."</p>}.into_any(),
    name=>view!{<label>{if name=="Tags"{"Replace tags · comma separated, up to 12"}else{"Replace category"}}<input class="yc-input" placeholder="Leave blank to clear" bind:value=value/></label>}.into_any()
    }}
    <button class="yc-btn" type="submit" disabled=move ||!selected.with(|v|(1..=100).contains(&v.len()))>"Apply to selected"</button>
    <button class="yc-btn" type="button" on:click=move |_|selected.set(Vec::new())>"Clear selection"</button>
    </fieldset><p role="status">{message}</p></form></details>
    }
}

#[component]
fn Routine(
    habit: HabitItem,
    set_habits: WriteSignal<Vec<HabitItem>>,
    updating: RwSignal<bool>,
) -> impl IntoView {
    let id = habit.id;
    let prompt = RwSignal::new(
        habit
            .prompt_at
            .map(|t| t.format("%H:%M").to_string())
            .unwrap_or_default(),
    );
    let name = RwSignal::new(habit.routine.clone());
    let days = RwSignal::new(habit.weekdays.clone());
    let position = RwSignal::new(habit.sort_order.to_string());
    let target = RwSignal::new(habit.target_per_week.to_string());
    let quantity = RwSignal::new(
        habit
            .quantity_target
            .map(|v| v.to_string())
            .unwrap_or_default(),
    );
    let unit = RwSignal::new(habit.unit.clone().unwrap_or_default());
    let auth = expect_context::<AuthState>();
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if updating.get_untracked() {
            return;
        }
        updating.set(true);
        let body = yearcraft_shared::RoutinePlan {
            prompt_at: chrono::NaiveTime::parse_from_str(&prompt.get_untracked(), "%H:%M").ok(),
            quantity_target: quantity.get_untracked().parse().ok(),
            unit: (!unit.get_untracked().trim().is_empty()).then(|| unit.get_untracked()),
            routine: name.get_untracked(),
            weekdays: days.get_untracked(),
            position: position.get_untracked().parse().unwrap_or(-1),
            target: target.get_untracked().parse().unwrap_or(0),
        };
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>(
                "PUT",
                &format!("/api/habits/{id}/routine"),
                &body,
            )
            .await
            {
                Ok(_) => match api::get_json::<Vec<HabitItem>>(&format!(
                    "/api/habits?date={}",
                    today_naive()
                ))
                .await
                {
                    Ok(list) => {
                        set_habits.set(list);
                        auth.show_toast("Routine saved.")
                    }
                    Err(e) => auth.show_toast(e),
                },
                Err(e) => auth.show_toast(e),
            }
            updating.set(false)
        })
    };
    let status = if habit.completed_today {
        "Done"
    } else if habit.skipped_today {
        "Skipped"
    } else if !habit.scheduled_today {
        "Rest day"
    } else if !habit.needs_checkin() {
        "Weekly goal met"
    } else {
        "Open"
    };
    let title = if habit.routine.is_empty() {
        "Routine".into()
    } else {
        format!("{} · {}", habit.routine, habit.sort_order)
    };
    view! {<details>
        <summary>{title}" · "{status}</summary>
        <p>{format!("Last 28 days · {} completed · {} intentionally skipped",habit.recent_done,habit.recent_skips)}</p>
        <form on:submit=save>
        <label>"Routine name"<input class="yc-input" maxlength="60" placeholder="Morning, evening…" bind:value=name/></label>
        <label>"Order in routine"<input class="yc-input" type="number" min="0" max="999" required bind:value=position/></label>
        <label>"Available days (1 Monday to 7 Sunday)"<input class="yc-input" pattern="[1-7]{1,7}" required bind:value=days/></label>
        <label>"Daily quantity (optional)"<input class="yc-input" type="number" min="1" max="1000000" bind:value=quantity/></label>
    <label>"Unit (such as pages)"<input class="yc-input" maxlength="24" bind:value=unit/></label>
    <label class="yc-field"><span>"Show in briefing from (optional, local time)"</span><input class="yc-input" type="time" bind:value=prompt/></label>
        <p>"Checked when the briefing loads. Clear the time for any time of day. No alarm is sent."</p>
        <label>"Target in seven days"<input class="yc-input" type="number" min="1" max="7" required bind:value=target/></label>
        <p>"Use the same name to group activities. Skips and rest days stay out of reminders."</p>
        <button class="yc-btn" disabled=updating>"Save routine"</button>
        </form></details>}
}
