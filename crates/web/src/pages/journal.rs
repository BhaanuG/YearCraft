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
    </Card><Notes/>
    }
}

#[component]
fn Notes() -> impl IntoView {
    use yearcraft_shared::Note;
    let auth = expect_context::<AuthState>();
    let rows = RwSignal::new(Vec::<Note>::new());
    let unreadable = RwSignal::new(false);
    let editor = NodeRef::<leptos::html::Input>::new();
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if let Some(input) = editor.get() {
            let _ = input.focus();
        }
    });
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let editing = RwSignal::new(None::<(uuid::Uuid, i64)>);
    let query = RwSignal::new(String::new());
    let collection = RwSignal::new(String::new());
    let title = RwSignal::new(String::new());
    let body = RwSignal::new(String::new());
    let pinned = RwSignal::new(false);
    let favorite = RwSignal::new(false);
    let archived = RwSignal::new(false);
    let filter = RwSignal::new("Active".to_string());
    let loaded = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    let key = RwSignal::new(None::<[u8; 32]>);
    let pending = RwSignal::new(Vec::<(String, Note)>::new());
    let goals = RwSignal::new(Vec::<(uuid::Uuid, String)>::new());
    let projects = RwSignal::new(Vec::<(uuid::Uuid, String)>::new());
    let goal = RwSignal::new(String::new());
    let project = RwSignal::new(String::new());
    let history = RwSignal::new(Vec::<Note>::new());
    let cursor = RwSignal::new(None::<(String, String, uuid::Uuid)>);
    let fill = move |n: &Note| {
        goal.set(n.goal_id.map(|v| v.to_string()).unwrap_or_default());
        project.set(n.project_id.map(|v| v.to_string()).unwrap_or_default());
        title.set(n.title.clone());
        body.set(n.body.clone());
        collection.set(n.collection.clone());
        favorite.set(n.favorite);
        pinned.set(n.pinned);
        archived.set(n.archived);
    };
    let page = move |more: bool| {
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        let text = query.get_untracked();
        let which = filter.get_untracked();
        let last = cursor
            .get_untracked()
            .filter(|(t, w, _)| more && *t == text && *w == which)
            .map(|c| c.2);
        busy.set(true);
        api::spawn(async move {
            let req = (owner, text.clone(), last, which.clone());
            let response = api::send_json::<_, Vec<Note>>("POST", "/api/notes", &req).await;
            if busy.try_get_untracked().is_none() || auth.user_id.get_untracked() != Some(owner) {
                return;
            }
            match response {
                Ok(list) => {
                    let next = if list.len() == 25 {
                        Some((text, which, list[24].id))
                    } else {
                        None
                    };
                    cursor.set(next);
                    rows.update(|items| {
                        if last.is_none() {
                            items.clear()
                        }
                        for n in list {
                            if !items.iter().any(|v| v.id == n.id) {
                                items.push(n)
                            }
                        }
                    });
                    status.set("Search updated.".into())
                }
                Err(e) => status.set(e),
            }
            busy.set(false)
        })
    };
    let revisions = move |_| {
        let Some((id, rev)) = editing.get_untracked() else {
            return;
        };
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        busy.set(true);
        api::spawn(async move {
            let result = api::get_json::<Vec<Note>>(&format!("/api/notes/{id}/history")).await;
            if editing.try_get_untracked() != Some(Some((id, rev)))
                || auth.user_id.get_untracked() != Some(owner)
            {
                return;
            }
            match result {
                Ok(list) => {
                    status.set(
                        if list.is_empty() {
                            "No earlier revisions."
                        } else {
                            "Preview an earlier revision before saving."
                        }
                        .into(),
                    );
                    history.set(list)
                }
                Err(e) => status.set(e),
            }
            busy.set(false)
        })
    };
    let selected = RwSignal::new(None::<String>);
    let discard = move || {
        if let Some(id) = selected.get_untracked() {
            #[cfg(feature = "hydrate")]
            super::draft::remove(&id);
            pending.update(|q| q.retain(|(k, _)| k != &id));
            selected.set(None)
        }
    };
    let resume = move |id: String, n: Note| {
        selected.set(Some(id));
        fill(&n);
        editing.set(Some((n.id, n.revision)));
        status.set(
            "Recovered an unconfirmed save. Review it and save again, or discard edits.".into(),
        )
    };
    let close = move || {
        selected.set(None);
        history.set(Vec::new());
        goal.set(String::new());
        project.set(String::new());
        editing.set(None);
        title.set(String::new());
        body.set(String::new());
        collection.set(String::new());
        pinned.set(false);
        favorite.set(false);
        archived.set(false)
    };
    Effect::new(move |_| {
        auth.user_id.track();
        unreadable.set(false);
        pending.set(Vec::new());
        goals.set(Vec::new());
        projects.set(Vec::new());
        cursor.set(None);
        close();
        rows.set(Vec::new());
        query.set(String::new());
        loaded.set(false);
        #[cfg(feature = "hydrate")]
        key.set(None);
        busy.set(false);
        status.set(String::new())
    });
    let load = move |_| {
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        busy.set(true);
        status.set("Loading notes…".into());
        api::spawn(async move {
            let response = api::get_json::<yearcraft_shared::Notebook>("/api/notes").await;
            if auth.user_id.get_untracked() != Some(owner) || busy.try_get_untracked().is_none() {
                return;
            }
            match response {
                Ok(book) if book.owner == owner => {
                    goals.set(book.goals);
                    projects.set(book.projects);
                    cursor.set(None);
                    rows.set(book.notes);
                    loaded.set(true);
                    status.set(String::new());
                    #[cfg(feature = "hydrate")]
                    if let Some(secret) = book.key {
                        key.set(Some(secret));
                        let (queue, failed) = super::draft::recover(&secret);
                        unreadable.set(failed);
                        if queue.len() == 1 {
                            let (id, n) = queue[0].clone();
                            resume(id, n)
                        }
                        pending.set(queue);
                    }
                }
                Ok(_) => status.set("Your account changed. Reload the page.".into()),
                Err(e) => status.set(e),
            }
            busy.set(false)
        })
    };
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        let Some((id, revision)) = editing.get_untracked() else {
            return;
        };
        if busy.get_untracked() {
            return;
        }
        let mut n = Note {
            goal_id: goal.get().parse().ok(),
            project_id: project.get().parse().ok(),
            id,
            revision,
            title: title.get().trim().into(),
            body: body.get(),
            collection: collection.get().trim().into(),
            pinned: pinned.get(),
            favorite: favorite.get(),
            archived: archived.get(),
        };
        busy.set(true);
        status.set("Saving…".into());
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            let backed = if let Some(key) = key.get_untracked() {
                if let Some(slot) = super::draft::persist(&key, &n) {
                    discard();
                    selected.set(Some(slot.clone()));
                    pending.update(|q| q.push((slot, n.clone())));
                    true
                } else {
                    false
                }
            } else {
                false
            };
            #[cfg(not(feature = "hydrate"))]
            let backed = false;
            let result = api::send_json::<_, i64>("PUT", "/api/notes", &(owner, &n)).await;
            if auth.user_id.get_untracked() != Some(owner) || busy.try_get_untracked().is_none() {
                return;
            }
            match result {
                Ok(rev) => {
                    discard();
                    n.revision = rev;
                    filter.set(if n.archived { "Archive" } else { "Active" }.into());
                    query.set(String::new());
                    rows.update(|list| {
                        list.retain(|v| v.id != id);
                        list.insert(0, n);
                        list.sort_by_key(|v| !v.pinned)
                    });
                    close();
                    status.set("Note saved.".into())
                }
                Err(e) => status.set(format!("{e} {}",if backed{"Encrypted recovery available in this browser during this session. Retry when connected."}else{"Keep this tab open. Local recovery unavailable."})),
            }
            busy.set(false)
        })
    };
    view! {<Card><details><summary>"Private notes"</summary>
       <p>{if api::local_mode(){"Notes stay in this device's vault and are excluded from general search and recommendations. Wait for save confirmation before closing."}else{"Notes stay out of general search and recommendations. Save queues an encrypted copy on this browser until confirmed. Reopen notes online in the same session to retry. Signing out or losing your session makes unsynced edits unavailable."}}</p>
       <p role="status">{status}</p>
       <Show when=move ||unreadable.get()><p role="alert">"Some local saves could not be read. Storage may be unavailable, damaged or tied to another session. Keep any open edits until saved."</p></Show>
       <Show when=move ||editing.with(Option::is_none)>
       <button class="yc-btn" disabled=busy on:click=load>{move ||if loaded.get(){"Reload notes"}else{"Open notes"}}</button>
       <Show when=move ||loaded.get()>
       {move ||pending.get().into_iter().map(|(slot,n)|{
          let label=format!("Review pending save · {}",n.title);
          view!{<button class="yc-btn" disabled=busy on:click=move |_|resume(slot.clone(),n.clone())>{label}</button>}
       }).collect_view()}
       <button class="yc-btn" disabled=busy on:click=move |_|{editing.set(Some((uuid::Uuid::new_v4(),0)));status.set(String::new())}>"New note"</button>
       <label>"Search private notes"<input maxlength="200" disabled=busy type="search" class="yc-input" bind:value=query/></label>
       <p>"Filter loaded notes as you type. Search all notes for older matches."</p>
    <button class="yc-btn" disabled=busy on:click=move |_|page(false)>"Search all notes"</button>
    <Show when=move ||cursor.get().is_some_and(|(t,w,_)|t==query.get()&&w==filter.get())>
    <button class="yc-btn" disabled=busy on:click=move |_|page(true)>"Load more notes"</button></Show>
       <label>"Show notes"<select disabled=busy aria-label="Show notes" class="yc-select" bind:value=filter><option>"Active"</option><option>"Favorites"</option><option>"Archive"</option></select></label>
       {move ||{
       let text=query.get().trim().to_lowercase();let which=filter.get();
       let items=rows.get().into_iter().filter(|n|n.archived==(which=="Archive")&&(which!="Favorites"||n.favorite)&&[&n.title,&n.body,&n.collection].iter().any(|s|s.to_lowercase().contains(&text))).map(|n|{
       let label=format!("{}{} · {}",if n.pinned{"Pinned · "}else{""},n.title,n.collection);
       view!{<li><button type="button" class="yc-btn" disabled=busy on:click=move |_|{
       fill(&n);status.set(String::new());editing.set(Some((n.id,n.revision)))
       }>{label}</button></li>}
       }).collect::<Vec<_>>();
       if items.is_empty(){view!{<p>"No notes in this view."</p>}.into_any()}else{view!{<ul class="yc-list">{items}</ul>}.into_any()}
       }}
       </Show></Show>
       <Show when=move ||editing.with(Option::is_some)>
       <form on:submit=save><fieldset disabled=busy><legend>"Edit note"</legend>
       <label class="yc-field"><span>"Note title"</span><input node_ref=editor class="yc-input" maxlength="160" required bind:value=title/></label>
       <label class="yc-field"><span>"Collection"</span><input class="yc-input" maxlength="60" bind:value=collection/></label>
       <label class="yc-field"><span>"Note goal"</span><select aria-label="Note goal" class="yc-select" bind:value=goal><option value="">"No goal"</option>
    {move ||goals.get().into_iter().map(|(id,label)|view!{<option value=id.to_string() selected=move ||goal.get()==id.to_string()>{label}</option>}).collect_view()}</select></label>
    <label class="yc-field"><span>"Note project"</span><select aria-label="Note project" class="yc-select" bind:value=project><option value="">"No project"</option>
    {move ||projects.get().into_iter().map(|(id,label)|view!{<option value=id.to_string() selected=move ||project.get()==id.to_string()>{label}</option>}).collect_view()}</select></label>
       <label class="yc-field"><span>"Note text"</span><textarea rows="6" class="yc-input" maxlength="20000" bind:value=body/></label>
       <label><input type="checkbox" bind:checked=pinned/>"Pin note"</label>
       <label><input type="checkbox" bind:checked=favorite/>"Favorite note"</label>
       <label><input type="checkbox" bind:checked=archived/>"Archive note"</label>
       <Show when=move ||editing.get().is_some_and(|(_,v)|v>0)>
    <button type="button" class="yc-btn" on:click=revisions>"Earlier note revisions"</button>
    {move ||history.get().into_iter().map(|n|{
    let label=format!("Load revision {} into editor",n.revision);
    view!{<details><summary>{format!("Revision {} · {}",n.revision,n.title)}</summary>
    <p>{n.body.clone()}</p><p>"Loading replaces unsaved form edits. Only Save note updates the saved record."</p>
    <button type="button" class="yc-btn" on:click=move |_|{fill(&n);status.set("Earlier revision loaded. Review links before saving.".into())}>{label}</button></details>}
    }).collect_view()}
    </Show>
       <button class="yc-btn">"Save note"</button>
       <Show when=move ||selected.with(Option::is_some)>
       <button type="button" class="yc-btn" on:click=move |_|{close();status.set("Last attempted save queued. Review pending saves before signing out.".into())}>"Leave queued"</button>
       </Show>
       <Show when=move ||editing.get().is_some_and(|(_,v)|v>0)>
       <button type="button" class="yc-btn" on:click=move |_|{editing.set(Some((uuid::Uuid::new_v4(),0)));status.set("Save to create a separate copy.".into())}>"Keep as a new note"</button></Show>
       <button class="yc-btn" type="button" on:click=move |_|{discard();close();status.set(String::new())}>"Discard edits"</button>
       </fieldset></form></Show></details></Card>}
}
