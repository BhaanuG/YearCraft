//! Focus Studio — timestamp-based Pomodoro, deep work, and stopwatch with Neon persistence.
//! Uses epoch timestamps (`Date.now()`) + localStorage recovery so timers remain accurate
//! across inactive tabs, minimized windows, and page refreshes.

use crate::{api, components::Card, AuthState};
use chrono::{DateTime, Utc};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yearcraft_shared::{CreateFocusSessionRequest, FocusSession, TaskItem};

#[cfg(feature = "hydrate")]
const ACTIVE_KEY: &str = "yc_active_focus_v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveFocus {
    owner: Uuid,
    id: Uuid,
    paused_at: Option<f64>,
    paused_ms: f64,
    interruptions: i32,
    mode: String,
    planned_minutes: i32,
    started_at_ms: f64,
    task_id: Option<Uuid>,
}

#[cfg(feature = "hydrate")]
fn save_active(a: Option<&ActiveFocus>) {
    if api::local_mode() {
        return;
    }
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        match a {
            Some(v) => {
                if let Ok(json) = serde_json::to_string(v) {
                    let _ = storage.set_item(ACTIVE_KEY, &json);
                }
            }
            None => {
                let _ = storage.remove_item(ACTIVE_KEY);
            }
        }
    }
}

#[cfg(not(feature = "hydrate"))]
fn save_active(_a: Option<&ActiveFocus>) {}

#[cfg(feature = "hydrate")]
fn load_active() -> Option<ActiveFocus> {
    if api::local_mode() {
        return None;
    }
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten())?;
    let raw = storage.get_item(ACTIVE_KEY).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

#[cfg(not(feature = "hydrate"))]
fn load_active() -> Option<ActiveFocus> {
    None
}

#[cfg(feature = "hydrate")]
fn now_ms() -> f64 {
    js_sys::Date::now()
}

#[cfg(not(feature = "hydrate"))]
fn now_ms() -> f64 {
    Utc::now().timestamp_millis() as f64
}

impl ActiveFocus {
    fn elapsed(&self, now: f64) -> f64 {
        (self.paused_at.unwrap_or(now) - self.started_at_ms - self.paused_ms).max(0.)
    }
    fn toggle(&mut self, now: f64) {
        if let Some(at) = self.paused_at.take() {
            self.paused_ms += (now - at).max(0.)
        } else {
            self.paused_at = Some(now);
            self.interruptions += 1;
        }
    }
}
pub fn clear_timer() {
    save_active(None)
}
fn format_mm_ss(total_secs: i64) -> String {
    let s = total_secs.max(0);
    let mins = s / 60;
    let secs = s % 60;
    format!("{mins:02}:{secs:02}")
}

fn mode_label(mode: &str) -> &'static str {
    match mode {
        "deep_work" => "Deep Work",
        "break" => "Short Break",
        "stopwatch" => "Stopwatch",
        _ => "Pomodoro",
    }
}

#[component]
pub fn FocusPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (sessions, set_sessions) = signal(Vec::<FocusSession>::new());
    let (tasks, set_tasks) = signal(Vec::<TaskItem>::new());
    let (selected_mode, set_selected_mode) = signal("pomodoro".to_string());
    let (planned_mins, set_planned_mins) = signal(25i32);
    let (custom_mins, set_custom_mins) = signal(35i32);
    let (selected_task_id, set_selected_task_id) = signal(Option::<Uuid>::None);
    let (notes, set_notes) = signal(String::new());
    let (active, set_active) = signal(None::<ActiveFocus>);
    let (elapsed_secs, set_elapsed_secs) = signal(0i64);

    let saving = RwSignal::new(false);
    let loading_timer = RwSignal::new(api::local_mode());
    let checkpoint = move |timer: Option<ActiveFocus>| {
        if !api::local_mode() {
            save_active(timer.as_ref());
            set_active.set(timer);
            return;
        }
        if saving.get_untracked() || loading_timer.get_untracked() {
            return;
        }
        let owner = auth.user_id.get_untracked();
        let change = (active.get_untracked(), timer);
        saving.set(true);
        api::spawn(async move {
            let result =
                api::send_json::<_, serde_json::Value>("PUT", "/api/local/timer", &change).await;
            if saving.try_set(false).is_none() && auth.user_id.get_untracked() == owner {
                match result {
                    Ok(_) => set_active.set(change.1),
                    Err(e) => auth.show_toast(format!("Timer checkpoint failed. {e}")),
                }
            }
        });
    };
    // Restore the current account's timer before accepting another start.
    Effect::new(move |_| {
        let owner = auth.user_id.get();
        set_active.set(load_active().filter(|a| {
            Some(a.owner) == owner
                && (0.0..172800000.).contains(&(now_ms() - a.started_at_ms))
                && a.paused_ms >= 0.0
                && a.interruptions >= 0
        }));
        set_sessions.set(vec![]);
        set_tasks.set(vec![]);
        set_notes.set(String::new());
        set_selected_task_id.set(None);
        if owner.is_some() {
            api::spawn(async move {
                if api::local_mode() {
                    let restored = api::get_json::<Option<ActiveFocus>>("/api/local/timer").await;
                    if loading_timer.try_set(false).is_some()
                        || auth.user_id.get_untracked() != owner
                    {
                        return;
                    }
                    match restored {
                        Ok(Some(a))
                            if Some(a.owner) == owner
                                && (0.0..172800000.).contains(&(now_ms() - a.started_at_ms))
                                && a.paused_ms >= 0.0
                                && a.interruptions >= 0 =>
                        {
                            if matches!(active.try_get_untracked(), Some(None)) {
                                set_active.set(Some(a));
                            }
                        }
                        Ok(Some(a)) if Some(a.owner) == owner => {
                            set_active.set(Some(a));
                            auth.show_toast("Timer outside the recovery window. Review and discard it before starting another.");
                        }
                        Err(e) => auth.show_toast(e),
                        _ => {}
                    }
                }
                if let Ok(list) = api::get_json::<Vec<FocusSession>>("/api/focus-sessions").await {
                    if auth.user_id.get_untracked() != owner {
                        return;
                    }
                    set_sessions.set(list);
                }
                if let Ok(list) = api::get_json::<Vec<TaskItem>>("/api/tasks").await {
                    if auth.user_id.get_untracked() != owner {
                        return;
                    }
                    set_tasks.set(list.into_iter().filter(|t| !t.completed).collect());
                }
            });
        }
    });

    // Timestamp-based ticking (immune to browser tab throttling).
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        let handle = set_interval_with_handle(
            move || {
                if let Some(a) = active.get_untracked() {
                    let secs = (a.elapsed(now_ms()) / 1000.0).floor() as i64;
                    set_elapsed_secs.set(secs.max(0));
                } else {
                    set_elapsed_secs.set(0);
                }
            },
            std::time::Duration::from_secs(1),
        );
        on_cleanup(move || {
            if let Ok(h) = handle {
                h.clear()
            }
        });
    });

    let start_session = move |_| {
        let raw_mode = selected_mode.get();
        let persisted_mode = if raw_mode == "custom" {
            "deep_work".to_string()
        } else {
            raw_mode.clone()
        };
        let planned = if raw_mode == "stopwatch" {
            0
        } else if raw_mode == "custom" {
            custom_mins.get().clamp(1, 240)
        } else {
            planned_mins.get()
        };
        let Some(owner) = auth.user_id.get_untracked() else {
            return;
        };
        let a = ActiveFocus {
            owner,
            id: Uuid::new_v4(),
            paused_at: None,
            paused_ms: 0.,
            interruptions: 0,
            mode: persisted_mode,
            planned_minutes: planned,
            started_at_ms: now_ms(),
            task_id: selected_task_id.get(),
        };
        checkpoint(Some(a));
        set_elapsed_secs.set(0);
    };

    let toggle = move |_| {
        if let Some(mut t) = active.get_untracked() {
            t.toggle(now_ms());
            checkpoint(Some(t))
        }
    };
    let finish_and_save = move |_| {
        if saving.get_untracked() {
            return;
        }
        let Some(a) = active.get_untracked() else {
            return;
        };
        let end_ms = a.paused_at.unwrap_or_else(now_ms);
        let actual_mins = (a.elapsed(end_ms) / 60000.).floor() as i32;
        if actual_mins < 1 {
            auth.show_toast("Record at least one full minute before logging.");
            return;
        }
        if auth.user_id.get_untracked() != Some(a.owner) {
            return;
        }
        saving.set(true);
        let mut frozen = a.clone();
        frozen.paused_at = Some(end_ms);
        save_active(Some(&frozen));
        set_active.set(Some(frozen));
        let started_at =
            DateTime::<Utc>::from_timestamp_millis(a.started_at_ms as i64).unwrap_or_else(Utc::now);
        let ended_at =
            DateTime::<Utc>::from_timestamp_millis(end_ms as i64).unwrap_or_else(Utc::now);
        let session_notes = notes.get().trim().to_string();

        api::spawn(async move {
            let body = CreateFocusSessionRequest {
                owner: a.owner,
                session_id: a.id,
                interruptions: a.interruptions,
                paused_ms: a.paused_ms as i64,
                task_id: a.task_id,
                mode: a.mode,
                planned_minutes: a.planned_minutes,
                actual_minutes: actual_mins,
                started_at,
                ended_at,
                notes: if session_notes.is_empty() {
                    None
                } else {
                    Some(session_notes)
                },
            };
            let result =
                api::send_json::<_, FocusSession>("POST", "/api/focus-sessions", &body).await;
            if result.is_ok() && load_active().is_some_and(|v| v.id == a.id) {
                clear_timer()
            }
            if saving.try_set(false).is_none() && auth.user_id.get_untracked() == Some(a.owner) {
                match result {
                    Ok(created) => {
                        set_active.set(None);
                        set_sessions.update(|l| {
                            l.retain(|s| s.id != created.id);
                            l.insert(0, created)
                        });
                        set_notes.set(String::new());
                        auth.show_toast(format!("Logged {actual_mins} min focus session."));
                    }
                    Err(e) => auth.show_toast(e),
                }
            }
        });
    };

    let cancel_session = move |_| {
        checkpoint(None);
        set_elapsed_secs.set(0);
    };

    let today_mins = move || {
        sessions
            .get()
            .into_iter()
            .filter(|s| s.today && s.mode != "break")
            .map(|s| s.actual_minutes)
            .sum::<i32>()
    };

    let display_timer = move || {
        if let Some(a) = active.get() {
            if a.mode == "stopwatch" {
                format_mm_ss(elapsed_secs.get())
            } else {
                let target = (a.planned_minutes as i64) * 60;
                format_mm_ss(target - elapsed_secs.get())
            }
        } else if selected_mode.get() == "stopwatch" {
            "00:00".to_string()
        } else if selected_mode.get() == "custom" {
            format_mm_ss((custom_mins.get().clamp(1, 240) as i64) * 60)
        } else {
            format_mm_ss((planned_mins.get() as i64) * 60)
        }
    };

    view! {
           <header class="yc-page-head">
               <div>
                   <div class="yc-eyebrow">"Deep Work"</div>
                   <h1>"Focus Studio"</h1>
               </div>
               <span class="yc-badge yc-badge-accent yc-num">{move || format!("{} / {} min today", today_mins(), auth.targets.get().focus_target_minutes)}</span>
           </header>

           <div class="yc-today-grid">
               <Card>
                   <div class="yc-row yc-mt-1">
                       <div class="yc-seg yc-seg-wrap">
                           {[
                               ("pomodoro", "Pomodoro 25m", 25),
                               ("deep_work", "Deep Work 50m", 50),
                               ("break", "Break 5m", 5),
                               ("stopwatch", "Stopwatch", 0),
                               ("custom", "Custom", custom_mins.get_untracked()),
                           ].into_iter().map(|(m, label, mins)| view! {
                               <button
                                   type="button"
                                   class=move || if selected_mode.get() == m { "yc-seg-btn active" } else { "yc-seg-btn" }
                                   disabled=move || active.get().is_some()
                                   on:click=move |_| {
                                       set_selected_mode.set(m.to_string());
                                       if m == "custom" {
                                           set_planned_mins.set(custom_mins.get_untracked().clamp(1, 240));
                                       } else {
                                           set_planned_mins.set(mins);
                                       }
                                   }
                               >{label}</button>
                           }).collect_view()}
                       </div>
                   </div>

                   <Show when=move || selected_mode.get() == "custom" && active.get().is_none()>
                       <div class="yc-row yc-mt-2" style="gap:8px;align-items:center;flex-wrap:wrap">
                           <label class="yc-eyebrow" for="yc-custom-timer-mins">"Minutes"</label>
                           <input
                               id="yc-custom-timer-mins"
                               type="number"
                               min="1"
                               max="240"
                               class="yc-input yc-num"
                               style="width:88px"
                               prop:value=move || custom_mins.get().to_string()
                               on:input=move |ev| {
                                   if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                       let clamped = v.clamp(1, 240);
                                       set_custom_mins.set(clamped);
                                       set_planned_mins.set(clamped);
                                   }
                               }
                           />
                           {[15, 30, 45, 60, 90].into_iter().map(|preset| view! {
                               <button
                                   type="button"
                                   class=move || if custom_mins.get() == preset { "yc-btn yc-btn-sm yc-btn-primary" } else { "yc-btn yc-btn-sm" }
                                   on:click=move |_| {
                                       set_custom_mins.set(preset);
                                       set_planned_mins.set(preset);
                                   }
                               >{format!("{preset}m")}</button>
                           }).collect_view()}
                       </div>
                   </Show>

                   <div style="text-align:center;padding:38px 16px">
                       <div class="yc-serif yc-num" style="font-size:clamp(3.2rem,8vw,5rem);letter-spacing:-0.03em;line-height:1">
                           {display_timer}
                       </div>
                       <p class="yc-subtle yc-mt-1">
                           {move || match active.get() {
                               Some(a) => format!("{} session running (timestamp-synced)", mode_label(&a.mode)),
                               None => "Timer stays accurate even if you switch tabs or reload.".to_string(),
                           }}
                       </p>

                       <div class="yc-row yc-mt-3" style="justify-content:center">
                           <Show
                               when=move || active.get().is_some()
                               fallback=move || view! {
                                   <button type="button" class="yc-btn yc-btn-primary yc-btn-lg" disabled=move ||saving.get()||loading_timer.get() on:click=start_session>"Start session"</button>
                               }
                           >
                               <button type="button" class="yc-btn" disabled=move ||saving.get() on:click=toggle>{move ||if active.get().is_some_and(|a|a.paused_at.is_some()){"Resume"}else{"Pause"}}</button>
    <button type="button" disabled=move ||saving.get() class="yc-btn yc-btn-primary yc-btn-lg" on:click=finish_and_save>"Finish & log"</button>
                               <button type="button" class="yc-btn yc-btn-ghost" disabled=move ||saving.get() on:click=cancel_session>"Discard"</button>
                           </Show>
                       </div>
                   </div>

                   <div class="yc-stack yc-mt-2" style="gap:10px">
                       <label class="yc-eyebrow">"Link to an open task (optional)"</label>
                       <select
                           class="yc-select" disabled=move ||active.get().is_some() prop:value=move ||active.get().and_then(|a|a.task_id).or(selected_task_id.get()).map(|id|id.to_string()).unwrap_or_default()
                           on:change=move |ev| {
                               let v = event_target_value(&ev);
                               set_selected_task_id.set(Uuid::parse_str(&v).ok());
                           }
                       >
                           <option value="">"No linked task"</option>
                           <For each=move || tasks.get() key=|t| t.id let:task>
                               <option value=task.id.to_string()>{task.title.clone()}</option>
                           </For>
                       </select>
                       <input
                           type="text"
                           class="yc-input"
                           placeholder="Optional session note or reflection..."
                           prop:value=notes
                           on:input=move |ev| set_notes.set(event_target_value(&ev))
                       />
                   </div>
               </Card>

               <Card>
                   <div class="yc-card-head">
                       <h2>"Session History"</h2>
                       <span class="yc-subtle yc-num">{move || format!("{} logged", sessions.get().len())}</span>
                   </div>
                   <Show
                       when=move || !sessions.get().is_empty()
                       fallback=|| view! {
                           <div class="yc-empty">"No focus sessions logged yet. Start one when you're ready."</div>
                       }
                   >
                       <ul class="yc-list">
                           <For each=move || sessions.get() key=|s| s.id let:s>
                               <li class="yc-task-row">
                                   <div>
                                       <div style="font-weight:500">{mode_label(&s.mode)}</div>
                                       <div class="yc-subtle yc-num">
                                           {format!("{} · {} min · {} pauses", s.local_start.format("%d %b, %H:%M"), s.actual_minutes,s.interruptions)}
                                       </div>
                                       {if !s.notes.is_empty() {
                                           view! { <div class="yc-subtle">{s.notes.clone()}</div> }.into_any()
                                       } else {
                                           view! { <span></span> }.into_any()
                                       }}
                                   </div>
                                   <button type="button" class="yc-icon-btn" aria-label="Delete session" on:click=move |_| {
                                       let sid = s.id;
                                       api::spawn(async move {
                                           if api::send_empty("DELETE", &format!("/api/focus-sessions/{sid}")).await.is_ok() {
                                               set_sessions.update(|l| l.retain(|x| x.id != sid));
                                           }
                                       });
                                   }>"×"</button>
                               </li>
                           </For>
                       </ul>
                   </Show>
               </Card>
           </div>
       }
}
#[test]
fn recovery_excludes_pauses() {
    let mut a = ActiveFocus {
        owner: Uuid::nil(),
        id: Uuid::nil(),
        started_at_ms: 0.,
        paused_ms: 0.,
        paused_at: None,
        interruptions: 0,
        planned_minutes: 25,
        task_id: None,
        mode: "pomodoro".into(),
    };
    a.toggle(60000.);
    let mut b: ActiveFocus = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    assert_eq!(b.elapsed(240000.), 60000.);
    b.toggle(240000.);
    assert_eq!(b.elapsed(300000.), 120000.);
    assert_eq!(b.interruptions, 1);
}
