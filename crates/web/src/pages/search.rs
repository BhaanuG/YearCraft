use crate::api;
use leptos::prelude::*;
use yearcraft_shared::{JournalEntry, SearchRequest, SearchResult};

#[component]
pub fn SearchRecords() -> impl IntoView {
    let term = RwSignal::new(String::new());
    let area = RwSignal::new("All".to_string());
    let results = RwSignal::new(Vec::<SearchResult>::new());
    let message = RwSignal::new(String::new());
    let journal = RwSignal::new(None::<JournalEntry>);
    let busy = RwSignal::new(false);
    let clear = move || {
        message.set(String::new());
        journal.set(None);
        results.set(Vec::new());
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        clear();
        let request = SearchRequest {
            term: term.get_untracked(),
            area: area.get_untracked(),
        };
        busy.set(true);
        message.set("Searching…".into());
        api::spawn(async move {
            match api::send_json::<_, Vec<SearchResult>>("POST", "/api/search", &request).await {
                Ok(mut list) => {
                    message.set(match list.len() {
                        0 => "No matches. Try fewer words or another area.".into(),
                        51 => "First 50 matches. Narrow your search to see more.".into(),
                        n => format!("{n} found"),
                    });
                    list.truncate(50);
                    results.set(list);
                }
                Err(e) => message.set(e),
            }
            busy.set(false);
        })
    };
    view! {
    <details>
    <summary>"Search my records"</summary>
    <form role="search" class="yc-inline-form" on:submit=submit>
    <input type="search" required maxlength="100" placeholder="Title, category or date" aria-label="Search words" class="yc-input" disabled=busy prop:value=term on:input=move |ev|{clear();term.set(event_target_value(&ev))}/>
    <select class="yc-select" aria-label="Search area" disabled=busy on:change=move |ev|{clear();area.set(event_target_value(&ev))}>
    {SearchRequest::AREAS.into_iter().map(|v|view!{<option value=v>{if v=="All"{"All except journal"}else{v}}</option>}).collect_view()}
    </select>
    <button class="yc-btn" type="submit" disabled=busy>"Search records"</button>
    </form>
    <p role="status">{message}</p>
    {move ||journal.get().map(|entry|view!{
    <article><h3>{entry.entry_date.to_string()}" · "{entry.title}</h3>
    <p style="white-space:pre-wrap;overflow-wrap:anywhere">{entry.content}</p>
    <button class="yc-btn" on:click=move |_|journal.set(None)>"Close entry"</button></article>})}
    <ul class="yc-list">{move ||results.get().into_iter().map(|row|{
    let label=format!("{} · {} · {}",row.area,row.label,row.details);
    view!{<li>{if row.area=="Journal"{
    let path=format!("/api/journal?date={}",row.details);
    view!{<button class="yc-btn" disabled=busy on:click=move |_|{
    let path=path.clone();
    journal.set(None);
    busy.set(true);
    api::spawn(async move{
    match api::get_json::<Option<JournalEntry>>(&path).await{
    Ok(Some(entry))=>journal.set(Some(entry)),
    Ok(None)=>message.set("Entry no longer available.".into()),
    Err(e)=>message.set(e)
    }
    busy.set(false)
    })
    }>{label}</button>}.into_any()
    }else{view!{<a href=row.link>{label}</a>}.into_any()}}</li>}
    }).collect_view()}</ul>
    </details>
    }
}

#[component]
pub fn Capture(
    refresh: RwSignal<u32>,
    snapshot: ReadSignal<Option<yearcraft_shared::DashboardSnapshot>>,
) -> impl IntoView {
    use yearcraft_shared::{
        nlp::capture_task, CreateCalendarEventRequest, CreateTransactionRequest,
    };
    let kind = RwSignal::new("Task".to_owned());
    let text = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let date = RwSignal::new(super::today_naive().to_string());
    let busy = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        let title = text.get_untracked().trim().to_string();
        let Ok(day) = date.get_untracked().parse::<chrono::NaiveDate>() else {
            message.set("Choose a date.".into());
            return;
        };
        let selected = kind.get_untracked();
        let value = amount.get_untracked();
        busy.set(true);
        message.set("Saving…".into());
        api::spawn(async move {
            let result = match selected.as_str() {
                "Expense" => match rust_decimal::Decimal::from_str_exact(&value) {
                    Ok(amount) => {
                        api::send_json::<_, serde_json::Value>(
                            "POST",
                            "/api/finances/transactions",
                            &CreateTransactionRequest {
                                amount,
                                category: title,
                                occurred_on: day,
                                is_income: false,
                                description: None,
                            },
                        )
                        .await
                    }
                    Err(_) => Err("Check the amount.".to_string()),
                },
                "Reminder" => {
                    api::send_json::<_, serde_json::Value>(
                        "POST",
                        "/api/calendar/events",
                        &CreateCalendarEventRequest {
                            title,
                            event_date: day,
                            start_time: None,
                            end_time: None,
                            description: None,
                            category: Some("reminder".into()),
                            all_day: Some(true),
                            weeks: None,
                            color: None,
                        },
                    )
                    .await
                }
                _ => {
                    api::send_json::<_, serde_json::Value>(
                        "POST",
                        "/api/tasks",
                        &capture_task(&title, day, true),
                    )
                    .await
                }
            };
            match result {
                Ok(_) => {
                    message.set(format!("{selected} saved."));
                    text.set(String::new());
                    amount.set(String::new());
                    refresh.update(|v| *v += 1);
                }
                Err(e) => message.set(e),
            }
            busy.set(false);
        })
    };
    view! {
    <details><summary>"Quick capture"</summary>
    <form class="yc-inline-form" on:submit=save>
    <select class="yc-select" disabled=busy aria-label="Capture type" on:change=move |ev|{kind.set(event_target_value(&ev));message.set(String::new());text.set(String::new());amount.set(String::new());date.set(super::today_naive().to_string())}>
    <option>"Task"</option><option>"Reminder"</option><option>"Expense"</option>
    </select>
    <input class="yc-input" required disabled=busy maxlength=move ||if kind.get()=="Expense"{80}else{200} aria-label="Capture text" placeholder=move ||if kind.get()=="Expense"{"Category"}else{"What to remember"} bind:value=text/>
    {move ||if kind.get()=="Task"{
    let task=capture_task(&text.get(),super::today_naive(),true);
    view!{<span>{task.due_date.map(|d|format!("Due {d} {}",task.recurrence.unwrap_or_default())).unwrap_or_else(||"Inbox · add a date like tomorrow to schedule".into())}</span>}.into_any()
    }else{view!{<input type="date" required disabled=busy aria-label="Capture date" class="yc-input" bind:value=date/>}.into_any()}}
    {move ||(kind.get()=="Expense").then(||view!{<label>{move ||snapshot.get().map(|s|s.currency)}<input type="number" class="yc-input" min="0.01" step="0.01" required disabled=busy aria-label="Expense amount" bind:value=amount/></label>})}
    <button class="yc-btn" disabled=move ||busy.get()||snapshot.get().is_none() type="submit">"Save item"</button>
    </form>
    <p role="status">{message}</p></details>
    }
}
