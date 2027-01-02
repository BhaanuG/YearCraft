//! Health & Vitality page — progress rings, hydration, workouts, and meals.

use super::{today_naive, CheckedBody, CreateMealBody};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use rust_decimal::Decimal;
use yearcraft_shared::{
    CreateWorkoutRequest, HealthLog, MealItem, UpsertHealthLogRequest, WorkoutItem, WORKOUT_TYPES,
};
#[component]
fn ActivityRing(percent: Signal<u8>, color: &'static str, label: Signal<String>) -> impl IntoView {
    let radius = 32.0f32;
    let circumference = 2.0 * std::f32::consts::PI * radius;
    let dash_offset = move || circumference * (1.0 - (percent.get().min(100) as f32 / 100.0));

    view! {
        <div class="yc-ring-wrap">
            <svg viewBox="0 0 78 78" width="78" height="78" style="transform:rotate(-90deg)">
                <circle cx="39" cy="39" r=radius fill="none" stroke="var(--yc-border)" stroke-width="7"/>
                <circle
                    cx="39"
                    cy="39"
                    r=radius
                    fill="none"
                    stroke=color
                    stroke-width="7"
                    stroke-linecap="round"
                    stroke-dasharray=circumference
                    stroke-dashoffset=dash_offset
                />
            </svg>
            <div class="yc-ring-value">{label}</div>
        </div>
    }
}

#[component]
pub fn HealthPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (sleep_hrs, set_sleep_hrs) = signal(String::new());
    let (sleep_quality, set_sleep_quality) = signal(4i16);
    let (water, set_water) = signal(0i16);
    let (steps, set_steps) = signal(0i32);
    let (workout_type, set_workout_type) = signal("Walk".to_string());
    let (duration, set_duration) = signal(30i32);
    let (workouts, set_workouts) = signal(Vec::<WorkoutItem>::new());
    let (meal_input, set_meal_input) = signal(String::new());
    let (meal_type, set_meal_type) = signal("Breakfast".to_string());
    let (meals, set_meals) = signal(Vec::<MealItem>::new());

    let refresh = RwSignal::new(0u32);
    let saved = RwSignal::new(None::<HealthLog>);
    let pending = RwSignal::new(true);
    let save_status = RwSignal::new(String::new());
    Effect::new(move |_| {
        let generation = refresh.get();
        let owner = auth.user_id.get();
        saved.set(None);
        pending.set(owner.is_some());
        save_status.set(String::new());
        set_sleep_quality.set(4);
        set_sleep_hrs.set(String::new());
        set_water.set(0);
        set_steps.set(0);
        set_meals.set(Vec::new());
        set_workouts.set(Vec::new());
        if owner.is_some() {
            api::spawn(async move {
                let loaded =
                    api::get_json::<Option<HealthLog>>(&format!("/api/health-logs?date={today}"))
                        .await;
                if refresh.try_get_untracked() != Some(generation)
                    || auth.user_id.get_untracked() != owner
                {
                    return;
                }
                match loaded {
                    Ok(log) => {
                        saved.set(log);
                        pending.set(false);
                    }
                    Err(_) => save_status
                        .set("Could not load daily measurements. Reload before editing.".into()),
                }
                if let Some(h) = saved.get_untracked() {
                    set_water.set(h.water_glasses);
                    set_steps.set(h.steps);
                    if let Some(sh) = h.sleep_hours {
                        set_sleep_hrs.set(sh.to_string());
                    }
                    if let Some(sq) = h.sleep_quality {
                        set_sleep_quality.set(sq);
                    }
                }
                if let Ok(w) = api::get_json::<Vec<WorkoutItem>>("/api/workouts").await {
                    if refresh.try_get_untracked() == Some(generation)
                        && auth.user_id.get_untracked() == owner
                    {
                        set_workouts.set(w);
                    }
                }
                if let Ok(m) = api::get_json::<Vec<MealItem>>("/api/meals").await {
                    if refresh.try_get_untracked() == Some(generation)
                        && auth.user_id.get_untracked() == owner
                    {
                        set_meals.set(m);
                    }
                }
            });
        }
    });

    let persist = move |w: i16, s: i32, sleep: bool| {
        let owner = auth.user_id.get_untracked();
        if owner.is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        if pending.get_untracked() {
            return;
        }
        let generation = refresh.get_untracked();
        let old = saved.get_untracked();
        let (hours, quality) = if sleep {
            let Ok(hours) = Decimal::from_str_exact(sleep_hrs.get_untracked().trim()) else {
                save_status.set("Check sleep hours.".into());
                return;
            };
            (Some(hours), Some(sleep_quality.get_untracked().clamp(1, 5)))
        } else {
            (
                old.as_ref().and_then(|h| h.sleep_hours),
                old.as_ref().and_then(|h| h.sleep_quality),
            )
        };
        pending.set(true);
        save_status.set("Saving measurements…".into());
        api::spawn(async move {
            let body = UpsertHealthLogRequest {
                logged_on: today,
                water_glasses: w.clamp(0, 30),
                sleep_hours: hours,
                sleep_quality: quality,
                steps: s.max(0),
                notes: old.and_then(|h| h.notes),
            };
            let result = api::send_json::<_, HealthLog>("PUT", "/api/health-logs", &body).await;
            if refresh.try_get_untracked() != Some(generation)
                || auth.user_id.get_untracked() != owner
            {
                return;
            }
            pending.set(false);
            match result {
                Ok(h) => {
                    set_water.set(h.water_glasses);
                    set_steps.set(h.steps);
                    saved.set(Some(h));
                    save_status.set("Measurements saved.".into());
                }
                Err(e) => save_status.set(format!("Measurements not saved. {e}")),
            }
        });
    };

    let water_pct = Signal::derive(move || {
        let tgt = auth.targets.get().water_target_glasses.max(1) as u16;
        ((water.get().max(0) as u16 * 100) / tgt).min(100) as u8
    });
    let steps_pct = Signal::derive(move || {
        let tgt = auth.targets.get().steps_target.max(1) as u64;
        ((steps.get().max(0) as u64 * 100) / tgt).min(100) as u8
    });
    let sleep_pct = Signal::derive(move || {
        let tgt = auth.targets.get().sleep_target_hours.max(1.0);
        let h = sleep_hrs.get().trim().parse::<f32>().unwrap_or(0.0);
        ((h / tgt) * 100.0).clamp(0.0, 100.0) as u8
    });

    let log_workout = move |_| {
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let wt = workout_type.get();
        let dur = duration.get();
        api::spawn(async move {
            let body = CreateWorkoutRequest {
                logged_on: today,
                workout_type: wt,
                duration_minutes: dur,
                calories: None,
                notes: None,
            };
            match api::send_json::<_, WorkoutItem>("POST", "/api/workouts", &body).await {
                Ok(c) => set_workouts.update(|l| l.insert(0, c)),
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let feedback = RwSignal::new(String::new());
    let add_meal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let desc = meal_input.get().trim().to_string();
        if desc.is_empty() {
            return;
        }
        let mt = meal_type.get();
        api::spawn(async move {
            let body = CreateMealBody {
                logged_on: today,
                meal_type: mt,
                description: desc,
            };
            match api::send_json::<_, MealItem>("POST", "/api/meals", &body).await {
                Ok(c) => {
                    set_meals.update(|l| l.insert(0, c));
                    set_meal_input.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Wellness"</div>
                <h1>"Health & Vitality"</h1>
            </div>
        </header>

        <p role="status">{save_status}</p>
        <div class="yc-rings-grid">
            <Card class="yc-ring-card">
                <ActivityRing
                    percent=water_pct
                    color="#3b82a6"
                    label=Signal::derive(move || format!("{}/{}", water.get(), auth.targets.get().water_target_glasses))
                />
                <div>
                    <h3>"Hydration"</h3>
                    <p class="yc-subtle">{move || format!("Daily goal: {} glasses", auth.targets.get().water_target_glasses)}</p>
                    <div class="yc-row yc-mt-1">
                        <button type="button" disabled=pending class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| { let max_g = auth.targets.get_untracked().water_target_glasses.max(1); let v = (water.get() + 1).min(max_g); persist(v, steps.get(), false); }>"+1"</button>
                        <button type="button" disabled=pending aria-label="Reset water" class="yc-btn yc-btn-sm" on:click=move |_| { persist(0, steps.get(), false); }>"Reset"</button>
                    </div>
                </div>
            </Card>

            <Card class="yc-ring-card">
                <ActivityRing percent=steps_pct color="#2d6a4f" label=Signal::derive(move || format!("{}k", steps.get() / 1000))/>
                <div>
                    <h3>"Movement"</h3>
                    <p class="yc-subtle yc-num">{move || format!("{} / {} steps", steps.get(), auth.targets.get().steps_target)}</p>
                    <div class="yc-row yc-mt-1">
                        <button type="button" disabled=pending class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| { persist(water.get(), steps.get().saturating_add(1000), false); }>"+1k"</button>
                        <button type="button" disabled=pending aria-label="Reset steps" class="yc-btn yc-btn-sm" on:click=move |_| { persist(water.get(), 0, false); }>"Reset"</button>
                    </div>
                </div>
            </Card>

            <Card class="yc-ring-card">
                <ActivityRing percent=sleep_pct color="#9a6b2f" label=Signal::derive(move || format!("{}h", sleep_hrs.get()))/>
                <div>
                    <h3>"Sleep"</h3>
                    <form
                        class="yc-row yc-mt-1"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            persist(water.get(), steps.get(), true);
                        }
                    >
                        <input aria-label="Sleep hours" type="number" min="0" max="24" step="0.01" required class="yc-input" style="width:68px;padding:4px 8px" prop:value=sleep_hrs on:input=move |ev| set_sleep_hrs.set(event_target_value(&ev))/>
                        <button type="submit" disabled=pending class="yc-btn yc-btn-sm">"Save"</button>
                    </form>
                </div>
            </Card>
        </div>

        <div class="yc-health-bottom">
            <Card>
                <h2>"Workouts"</h2>
                <div class="yc-seg yc-seg-wrap yc-mt-2">
                    {WORKOUT_TYPES.into_iter().map(|wt| view! {
                        <button type="button" class=move || if workout_type.get() == wt { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_workout_type.set(wt.to_string())>{wt}</button>
                    }).collect_view()}
                </div>
                <div class="yc-row yc-mt-2">
                    <div class="yc-seg">
                        {[15i32, 30, 45, 60, 90].into_iter().map(|m| view! {
                            <button type="button" class=move || if duration.get() == m { "yc-seg-btn active" } else { "yc-seg-btn" } on:click=move |_| set_duration.set(m)>{format!("{m}m")}</button>
                        }).collect_view()}
                    </div>
                    <button type="button" class="yc-btn yc-btn-primary yc-btn-sm" on:click=log_workout>"Log workout"</button>
                </div>
                <ul class="yc-list yc-mt-2">
                    <For each=move || workouts.get() key=|w| w.id let:w>
                        <li class="yc-task-row">
                            <span>{w.workout_type.clone()}</span>
                            <div class="yc-row">
                                <span class="yc-badge yc-num">{format!("{} min", w.duration_minutes)}</span>
                                <button type="button" class="yc-icon-btn" aria-label=format!("Delete {} workout",w.workout_type) on:click=move |_| {
                                    let wid = w.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/workouts/{wid}")).await.is_ok() {
                                            set_workouts.update(|l| l.retain(|x| x.id != wid));
                                        }else{auth.show_toast("Could not remove workout. Retry when connected.");}
                                    });
                                }>"×"</button>
                            </div>
                        </li>
                    </For>
                </ul>
            </Card>

            <Card>
                <h2>"Meals & Groceries"</h2><p role="status">{feedback}</p>
                <form class="yc-inline-form yc-mt-2" on:submit=add_meal>
                    <select aria-label="Meal category" class="yc-select" on:change=move |ev| set_meal_type.set(event_target_value(&ev))>
                        <option>"Breakfast"</option>
                        <option>"Lunch"</option>
                        <option>"Dinner"</option>
                        <option>"Snack"</option>
                        <option>"Grocery"</option>
                    </select>
                    <input type="text" class="yc-input" aria-label="Meal or grocery item" required maxlength="240" placeholder="Add meal or item..." prop:value=meal_input on:input=move |ev| set_meal_input.set(event_target_value(&ev))/>
                    <button type="submit" class="yc-btn yc-btn-primary yc-btn-sm">"Add"</button>
                </form>
                <ul class="yc-list yc-mt-2">
                    <For each=move || meals.get() key=|m| (m.id, m.checked) let:item>
                        <li class="yc-task-row">
                            <label class="yc-check-label">
                                <input type="checkbox" class="yc-checkbox" prop:checked=item.checked on:click=move |ev| {
                                    ev.prevent_default();
                                    feedback.set("Saving…".into());
                                    let mid = item.id;
                                    let next = !item.checked;
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/meals/{mid}"), &CheckedBody { checked: next }).await.is_ok() {
                                            set_meals.update(|l| { if let Some(m) = l.iter_mut().find(|x| x.id == mid) { m.checked = next; } });
                                            feedback.set("Meal updated.".into());
                                        }else{feedback.set("Meal update failed. Check your connection and retry.".into());}
                                    });
                                }/>
                                <span class=if item.checked { "yc-done" } else { "" }>{item.description.clone()}</span>
                            </label>
                            <div class="yc-row">
                                <span class="yc-badge">{item.meal_type.clone()}</span>
                                <button type="button" class="yc-icon-btn" aria-label=format!("Delete {}",item.description) on:click=move |_| {
                                    let mid = item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/meals/{mid}")).await.is_ok() {
                                            set_meals.update(|l| l.retain(|x| x.id != mid));
                                            feedback.set("Meal removed.".into());
                                        }else{feedback.set("Could not remove meal. Retry when connected.".into());}
                                    });
                                }>"×"</button>
                            </div>
                        </li>
                    </For>
                </ul>
            </Card>
        </div>

        <WellnessPrivacy refresh/>
        <Card>
            <div class="yc-card-head">
                <div>
                    <div class="yc-eyebrow">"Mental Reset"</div>
                    <h2>"Guided 4-6 Breathing Exercise"</h2>
                </div>
                <span class="yc-badge yc-badge-accent">"Inhale 4s · Exhale 6s"</span>
            </div>
            <div class="yc-breath-wrap">
                <div class="yc-breath-orb" aria-hidden="true"></div>
                <p class="yc-muted">"Follow the circle gently — breathe in as it expands, release slowly as it settles. Three calm rounds can lower tension quickly."</p>
            </div>
        </Card>

        <Card>
            <div class="yc-card-head">
                <div>
                    <div class="yc-eyebrow">"Animated Companion"</div>
                    <h2>"Wellness Check-In Reminders"</h2>
                </div>
                <button
                    type="button"
                    class="yc-btn yc-btn-sm yc-btn-primary"
                    on:click=move |_| {
                        #[cfg(feature = "hydrate")]
                        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                            let _ = s.set_item("yc_wellness_preview", "1");
                        }
                    }
                >"Preview reminder now"</button>
            </div>
            <p class="yc-subtle">
                "Our animated Sprout companion gently pops up inside YearCraft to remind you about water, stretching, eyes, and mood."
            </p>
            <div class="yc-row yc-mt-2" style="gap:10px;flex-wrap:wrap">
                <span class="yc-eyebrow">"Every"</span>
                {[15, 30, 45, 60].into_iter().map(|mins| view! {
                    <button
                        type="button"
                        class="yc-btn yc-btn-sm"
                        on:click=move |_| {
                            #[cfg(feature = "hydrate")]
                            if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                                let _ = s.set_item("yc_wellness_enabled", "true");
                                let _ = s.set_item("yc_wellness_interval", &mins.to_string());
                            }
                            auth.show_toast(format!("Companion reminder set to every {mins} min."));
                        }
                    >{format!("{mins}m")}</button>
                }).collect_view()}
                <button
                    type="button"
                    class="yc-btn yc-btn-sm yc-btn-ghost"
                    on:click=move |_| {
                        #[cfg(feature = "hydrate")]
                        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                            let _ = s.set_item("yc_wellness_enabled", "false");
                        }
                        auth.show_toast("Companion reminders paused.");
                    }
                >"Pause"</button>
            </div>
            <div class="yc-row yc-mt-2" style="gap:8px;flex-wrap:wrap">
                <button
                    type="button"
                    class="yc-btn yc-btn-sm yc-btn-primary"
                    on:click=move |_| {
                        if auth.user_id.get().is_none() {
                            auth.auth_modal_open.set(true);
                            #[cfg(feature = "hydrate")]
                            return;
                        }
                        #[cfg(feature = "hydrate")]
                        {
                            let script = r#"(async () => {
                                if (!('Notification' in window) || !('serviceWorker' in navigator) || !('PushManager' in window)) {
                                    return 'unsupported';
                                }
                                const perm = await Notification.requestPermission();
                                if (perm !== 'granted') return 'denied';
                                const r = await fetch('/api/push/vapid-public-key', { credentials: 'include' });
                                if (!r.ok) return 'unconfigured';
                                const { public_key } = await r.json();
                                const pad = '='.repeat((4 - public_key.length % 4) % 4);
                                const b64 = (public_key + pad).replace(/-/g, '+').replace(/_/g, '/');
                                const raw = atob(b64);
                                const key = new Uint8Array([...raw].map(c => c.charCodeAt(0)));
                                const reg = await navigator.serviceWorker.ready;
                                const sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
                                const json = sub.toJSON();
                                const save = await fetch('/api/push/subscribe', {
                                    method: 'POST',
                                    credentials: 'include',
                                    headers: { 'Content-Type': 'application/json' },
                                    body: JSON.stringify({ endpoint: json.endpoint, p256dh: json.keys.p256dh, auth: json.keys.auth })
                                });
                                return save.ok ? 'subscribed' : 'error';
                            })()"#;
                            api::spawn(async move {
                                match js_sys::eval(script) {
                                    Ok(val) => {
                                        let promise = js_sys::Promise::from(val);
                                        match wasm_bindgen_futures::JsFuture::from(promise).await {
                                            Ok(res) => {
                                                let s = res.as_string().unwrap_or_default();
                                                let msg = match s.as_str() {
                                                    "subscribed" => "Browser subscription registered.",
                                                    "denied" => "Notification permission was denied in your browser.",
                                                    "unsupported" => "This browser does not support Web Push.",
                                                    "unconfigured" => "Server VAPID keys are not configured yet.",
                                                    _ => "Could not save push subscription.",
                                                };
                                                auth.show_toast(msg);
                                            }
                                            Err(_) => auth.show_toast("Could not enable notifications."),
                                        }
                                    }
                                    Err(_) => auth.show_toast("Browser notification setup failed."),
                                }
                            });
                        }
                    }
                >"Enable background push"</button>
                <button
                    type="button"
                    class="yc-btn yc-btn-sm"
                    on:click=move |_| {
                        if auth.user_id.get().is_none() {
                            auth.auth_modal_open.set(true);
                            return;
                        }
                        api::spawn(async move {
                            match api::send_json::<_, serde_json::Value>(
                                "POST",
                                "/api/push/test",
                                &serde_json::json!({}),
                            )
                            .await
                            {
                                Ok(v) => {
                                    let sent = v.get("sent").and_then(|x| x.as_u64()).unwrap_or(0);
                                    auth.show_toast(format!("Test push sent to {sent} browser(s)."));
                                }
                                Err(e) => auth.show_toast(e),
                            }
                        });
                    }
                >"Send test notification"</button>
            </div>
            <p class="yc-subtle yc-mt-2">
                "Push delivery depends on browser permissions, device settings and server availability. Closing the app or server suspension may delay or prevent delivery."
            </p>
        </Card>
    }
}

#[component]
fn WellnessPrivacy(refresh: RwSignal<u32>) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let category = RwSignal::new("Sleep".to_string());
    let start = RwSignal::new(String::new());
    let end = RwSignal::new(String::new());
    let confirmed = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let reset = move |_| {
        confirmed.set(false);
        status.set(String::new())
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() || !confirmed.get_untracked() {
            return;
        }
        if start.get_untracked() > end.get_untracked() {
            status.set("Choose an end date on or after the start.".into());
            return;
        }
        let body = serde_json::json!({"owner":auth.user_id.get_untracked(),"start":start.get_untracked(),"end":end.get_untracked(),"category":category.get_untracked(),"confirmed":true});
        busy.set(true);
        confirmed.set(false);
        status.set("Deleting…".into());
        api::spawn(async move {
            match api::send_json::<_, u64>("POST", "/api/wellness/erase", &body).await {
                Ok(n) => {
                    status.set(format!("Records affected: {n}."));
                    refresh.update(|v| *v += 1);
                }
                Err(e) => status.set(e),
            }
            busy.set(false);
        });
    };
    view! {<Card><details><summary>"Delete wellness history"</summary>
    <form on:submit=submit style="background:var(--yc-surface);color:var(--yc-ink);padding:1rem"><fieldset disabled=busy><legend style="color:var(--yc-ink)">"Choose one category and an inclusive date range"</legend>
    <label class="yc-field" style="color:var(--yc-ink)">"History category"<select class="yc-select" bind:value=category on:change=reset>
    {["Sleep","Daily health","Mood","Workouts","Meals","Reminder history"].into_iter().map(|s|view!{<option>{s}</option>}).collect_view()}</select></label>
    <label class="yc-field" style="color:var(--yc-ink)">"Delete from"<input required class="yc-input" type="date" bind:value=start on:change=reset/></label>
    <label class="yc-field" style="color:var(--yc-ink)">"Delete through"<input required class="yc-input" type="date" bind:value=end on:change=reset/></label>
    <p style="color:var(--yc-ink)">"Daily health includes sleep, water, steps and health notes. Sleep alone keeps the other fields. Either clears wellness insights and their feedback, linked notices and affected sleep summaries. Reflections stay private and unchanged."</p>
    <label><input type="checkbox" bind:checked=confirmed required/>{move ||format!(" Permanently erase {} from {} through {}. This cannot be undone.",category.get(),start.get(),end.get())}</label>
    <button type="submit" class="yc-btn" disabled=move ||!confirmed.get()>"Confirm deletion"</button></fieldset>
    <p role="status">{status}</p></form></details></Card>}
}
