//! Goals & Milestones page — interactive mountain journey and goal cards.

use super::{CreatedId, MountainJourney};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::{
    calc::overall_goal_progress, CreateGoalRequest, GoalItem, UpdateGoalProgressRequest,
};
#[component]
pub fn GoalsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (goals, set_goals) = signal(Vec::<GoalItem>::new());
    let (title, set_title) = signal(String::new());
    let deadline = RwSignal::new(String::new());
    let (category, set_category) = signal("Personal".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    set_goals.set(list);
                }
            });
        }
    });

    let overall = Signal::derive(move || {
        let vals: Vec<i16> = goals.get().iter().map(|g| g.progress).collect();
        overall_goal_progress(&vals)
    });

    let add_goal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let cat = category.get();
        let target_date = match deadline.get().as_str() {
            "" => None,
            raw => match raw.parse() {
                Ok(day) => Some(day),
                Err(_) => {
                    auth.show_toast("Choose a valid deadline.");
                    return;
                }
            },
        };
        api::spawn(async move {
            let body = CreateGoalRequest {
                title: t,
                description: None,
                category: Some(cat),
                is_primary: Some(true),
                target_date,
            };
            match api::send_json::<_, CreatedId>("POST", "/api/goals", &body).await {
                Ok(_) => {
                    set_title.set(String::new());
                    deadline.set(String::new());
                    if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                        set_goals.set(list);
                    }
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"2027 Ascent"</div>
                <h1>"Goals & Milestones"</h1>
            </div>
            <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% overall", overall.get())}</span>
        </header>

        <Card>
            <MountainJourney progress=overall/>
            <form class="yc-inline-form yc-mt-3" on:submit=add_goal>
                <input type="text" class="yc-input" required maxlength="200" aria-label="Goal title" placeholder="Define a meaningful goal…" prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <label>"Deadline (optional)"<input class="yc-input" type="date" min="0001-01-01" max="9999-12-31" prop:value=deadline on:input=move |ev|deadline.set(event_target_value(&ev))/></label>
                <select aria-label="Goal category" class="yc-select" on:change=move |ev| set_category.set(event_target_value(&ev))>
                    <option>"Personal"</option>
                    <option>"Career"</option>
                    <option>"Health"</option>
                    <option>"Finance"</option>
                    <option>"Creative"</option>
                </select>
                <button type="submit" class="yc-btn yc-btn-primary">"Add goal"</button>
            </form>
        </Card>

        <Show
            when=move || !goals.get().is_empty()
            fallback=|| view! {
                <div class="yc-empty">
                    <div class="yc-empty-title">"Begin your ascent"</div>
                    "Add 2 to 4 meaningful goals to guide your year."
                </div>
            }
        >
            <div class="yc-goals-grid">
                <For each=move || goals.get() key=|g| (g.id, g.progress) let:goal>
                    <Card class="yc-card-tight">
                        <div class="yc-row-between">
                            <span class="yc-badge">{goal.category.clone()}</span>
                            <div class="yc-row" style="gap:4px">
                                <Show when=move || goal.progress == 100>
                                    <span class="yc-badge yc-badge-success">"Complete"</span>
                                </Show>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let gid = goal.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/goals/{gid}")).await.is_ok() {
                                            set_goals.update(|l| l.retain(|x| x.id != gid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                        </div>
                        <h3 class="yc-mt-2" style="font-size:1.02rem">
                            <a href=format!("/Goals/{}", goal.id) style="color:inherit;text-decoration:none">
                                {goal.title.clone()}
                            </a>
                        </h3>
                        {goal.target_date.map(|date|view!{<p class="yc-subtle">{format!("Due {date}")}</p>})}
                        <div class="yc-row-between yc-mt-2">
                            <span class="yc-subtle">"Progress"</span>
                            <span class="yc-num" style="font-weight:600;font-size:0.84rem">{format!("{}%", goal.progress)}</span>
                        </div>
                        <div class="yc-progress-track yc-mt-1">
                            <div class="yc-progress-fill" style=format!("width:{}%", goal.progress)></div>
                        </div>
                        <div class="yc-row yc-mt-2">
                            <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                let gid = goal.id;
                                let next = (goal.progress - 10).max(0);
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                        set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                    }
                                });
                            }>"−10%"</button>
                            <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" on:click=move |_| {
                                let gid = goal.id;
                                let next = (goal.progress + 10).min(100);
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                        set_goals.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == gid) { x.progress = next; } });
                                    }
                                });
                            }>"+10%"</button>
                        </div>
                    </Card>
                </For>
            </div>
        </Show>
    }
}
