use crate::{api, components::Card, AuthState};
use chrono::NaiveDate;
use leptos::prelude::*;
use yearcraft_shared::{JournalEntry, UpsertJournalRequest};

#[component]
pub fn Journal() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let date = RwSignal::new(super::today_naive());
    let title = RwSignal::new(String::new());
    let content = RwSignal::new(String::new());
    let saved = RwSignal::new(None);
    let ready = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let dirty = RwSignal::new(false);
    let status = RwSignal::new("Loading…".to_string());
    let versions = RwSignal::new(Vec::<JournalEntry>::new());
    let token = RwSignal::new(0_u64);
    let load = move || {
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        let selected = date.get_untracked();
        ready.set(false);
        versions.set(Vec::new());
        status.set("Loading…".into());
        api::spawn(async move {
            let response =
                api::get_json::<Option<JournalEntry>>(&format!("/api/journal?date={selected}"))
                    .await;
            if date.try_get_untracked() != Some(selected)
                || auth.user_id.get_untracked() != Some(owner)
            {
                return;
            }
            match response {
                Ok(row) => {
                    title.set(row.as_ref().map(|r| r.title.clone()).unwrap_or_default());
                    content.set(row.as_ref().map(|r| r.content.clone()).unwrap_or_default());
                    saved.set(row.map(|r| r.updated_at));
                    dirty.set(false);
                    ready.set(true);
                    status.set(
                        if saved.get_untracked().is_some() {
                            "Saved"
                        } else {
                            "New entry"
                        }
                        .into(),
                    );
                }
                Err(e) => status.set(e),
            }
        });
    };
    Effect::new(move |_| {
        auth.user_id.track();
        date.track();
        title.set(String::new());
        content.set(String::new());
        dirty.set(false);
        saved.set(None);
        ready.set(false);
        versions.set(Vec::new());
        load()
    });
    let save = move || {
        if busy.get_untracked() || !ready.get_untracked() || !dirty.get_untracked() {
            return;
        }
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        let body = UpsertJournalRequest {
            entry_date: date.get_untracked(),
            title: title.get_untracked(),
            content: content.get_untracked(),
            previous: saved.get_untracked(),
        };
        busy.set(true);
        status.set("Saving…".into());
        api::spawn(async move {
            let result = api::send_json::<_, JournalEntry>("PUT", "/api/journal", &body).await;
            if auth.user_id.get_untracked() != Some(owner) || busy.try_get_untracked() != Some(true)
            {
                return;
            }
            match result {
                Ok(entry) => {
                    saved.set(Some(entry.updated_at));
                    versions.set(Vec::new());
                    let changed = title.get_untracked() != entry.title
                        || content.get_untracked() != entry.content;
                    dirty.set(changed);
                    status.set(if changed { "Unsaved changes" } else { "Saved" }.into());
                }
                Err(e) => status.set(format!("Not saved. {e}")),
            }
            busy.set(false)
        })
    };
    let pending = RwSignal::new(false);
    Effect::new(move |_| {
        if pending.get() && !busy.get() {
            pending.set(false);
            save()
        }
    });
    let change = move || {
        pending.set(false);
        dirty.set(true);
        status.set("Unsaved changes".into());
        token.update(|n| *n += 1);
        let n = token.get_untracked();
        set_timeout(
            move || {
                if token.try_get_untracked() == Some(n) {
                    pending.set(true)
                }
            },
            std::time::Duration::from_millis(1200),
        );
    };
    let history = move |_| {
        let day = date.get_untracked();
        let owner = auth.user_id.get_untracked();
        api::spawn(async move {
            let result =
                api::get_json::<Vec<JournalEntry>>(&format!("/api/journal/history?date={day}"))
                    .await;
            if date.try_get_untracked() != Some(day) || auth.user_id.get_untracked() != owner {
                return;
            }
            match result {
                Ok(rows) => {
                    if rows.is_empty() {
                        auth.show_toast("No earlier versions for this day.")
                    }
                    versions.set(rows)
                }
                Err(e) => auth.show_toast(e),
            }
        })
    };
    view! {
    <Card>
    <h2>"Daily Journal"</h2>
    <label>"Entry date"<input class="yc-input" type="date" min="0001-01-01" max="9999-12-31" disabled=move ||dirty.get()||busy.get() prop:value=move ||date.get().to_string() on:change=move |ev|{if let Ok(d)=event_target_value(&ev).parse::<NaiveDate>(){date.set(d)}}/></label>
    <label>"Entry title"<input class="yc-input" maxlength="200" disabled=move ||!ready.get() prop:value=title on:input=move |ev|{title.set(event_target_value(&ev));change()}/></label>
    <textarea class="yc-textarea yc-textarea-editorial" aria-label="Journal text" rows="5" maxlength="50000" disabled=move ||!ready.get() placeholder="Write a few honest lines about your day." prop:value=content on:input=move |ev|{content.set(event_target_value(&ev));change()}></textarea>
    <p role="status">{status}</p>
    <button class="yc-btn" disabled=move ||busy.get()||!dirty.get() on:click=move |_|save()>"Save entry"</button>
    <button class="yc-btn" disabled=move ||busy.get()||dirty.get() on:click=history>"Earlier versions"</button>
    <p class="yc-subtle">"Autosaves after a pause. Wait for Saved before leaving. The last ten versions per day can be recovered."</p>
    <details><summary>"Reload saved entry"</summary>
    <button class="yc-btn" disabled=busy on:click=move |_|{pending.set(false);token.update(|n|*n+=1);load()}>"Discard draft and reload"</button></details>
    {move ||versions.get().into_iter().map(|entry|view!{
    <details><summary>{entry.updated_at.with_timezone(&chrono::Local).format("%d %b %Y · %H:%M:%S").to_string()}</summary>
    <h3>{entry.title.clone()}</h3><p style="white-space:pre-wrap;overflow-wrap:anywhere">{entry.content.clone()}</p>
    <button class="yc-btn" disabled=move ||busy.get()||dirty.get() on:click=move |_|{
    title.set(entry.title.clone());content.set(entry.content.clone());dirty.set(true);save()
    }>"Restore this version"</button></details>
    }).collect_view()}
    </Card>
    }
}
