//! Individual Goal Detail page (/goals/:id).

use super::MountainJourney;
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::{GoalItem, UpdateGoalProgressRequest};
#[component]
pub fn GoalDetailPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let params = leptos_router::hooks::use_params_map();
    let goal_id_str = move || params.read().get("id").unwrap_or_default();
    let (goal, set_goal) = signal(Option::<GoalItem>::None);
    let (loaded, set_loaded) = signal(false);

    Effect::new(move |_| {
        let id_text = goal_id_str();
        if auth.user_id.get().is_some() && !id_text.is_empty() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<GoalItem>>("/api/goals").await {
                    let found = list.into_iter().find(|g| g.id.to_string() == id_text);
                    set_goal.set(found);
                }
                set_loaded.set(true);
            });
        } else {
            set_goal.set(None);
            set_loaded.set(true);
        }
    });

    view! {
        <div class="yc-container yc-container-narrow" style="margin:0 auto">
            <header class="yc-page-head">
                <div>
                    <div class="yc-eyebrow">"Goal Detail"</div>
                    <h1>{move || goal.get().map(|g| g.title).unwrap_or_else(|| "Goal".to_string())}</h1>
                </div>
                <a href="/goals" class="yc-btn yc-btn-sm">"â† All goals"</a>
            </header>

            <Show
                when=move || goal.get().is_some()
                fallback=move || view! {
                    <div class="yc-empty">
                        <div class="yc-empty-title">
                            {move || if !loaded.get() { "Loading goal..." } else if auth.user_id.get().is_none() { "Sign in to view your goal" } else { "Goal not found" }}
                        </div>
                        <a href="/goals" class="yc-btn yc-btn-sm yc-mt-2">"Back to Goals"</a>
                    </div>
                }
            >
                {move || {
                    let g = goal.get()?;
                    let gid = g.id;
                    let prog = Signal::derive(move || goal.get().map(|x| x.progress.clamp(0, 100) as u8).unwrap_or(0));
                    Some(view! {
                        <Card>
                            <div class="yc-row-between">
                                <span class="yc-badge">{g.category.clone()}</span>
                                <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% complete", prog.get())}</span>
                            </div>
                            <div class="yc-mt-2">
                                <MountainJourney progress=prog/>
                            </div>
                            <div class="yc-progress-track yc-mt-3">
                                <div class="yc-progress-fill" style=move || format!("width:{}%", prog.get())></div>
                            </div>
                            <div class="yc-row yc-mt-3">
                                <button type="button" class="yc-btn" on:click=move |_| {
                                    let next = (prog.get() as i16 - 10).max(0);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goal.update(|opt| { if let Some(x) = opt { x.progress = next; } });
                                        }
                                    });
                                }>"âˆ’10%"</button>
                                <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| {
                                    let next = (prog.get() as i16 + 10).min(100);
                                    api::spawn(async move {
                                        if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/goals/{gid}/progress"), &UpdateGoalProgressRequest { progress: next }).await.is_ok() {
                                            set_goal.update(|opt| { if let Some(x) = opt { x.progress = next; } });
                                        }
                                    });
                                }>"+10%"</button>
                                <button type="button" class="yc-btn yc-btn-ghost" on:click=move |_| {
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/goals/{gid}")).await.is_ok() {
                                            set_goal.set(None);
                                            auth.show_toast("Goal deleted.");
                                        }
                                    });
                                }>"Delete goal"</button>
                            </div>
                        </Card>
                    })
                }}
            </Show>
        </div>
    }
}
