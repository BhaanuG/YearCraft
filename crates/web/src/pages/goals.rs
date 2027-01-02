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

    let refresh = RwSignal::new(0u32);
    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"2027 Ascent"</div>
                <h1>"Goals & Milestones"</h1>
            </div>
            <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}% overall", overall.get())}</span>
        </header><super::library::BalanceWheel/><Projects refresh/><super::study::Study goals refresh/>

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
                            <span class="yc-subtle">"Personal estimate"</span>
                            <span class="yc-num" style="font-weight:600;font-size:0.84rem">{format!("{}%", goal.progress)}</span>
                        </div>
                        <div class="yc-progress-track yc-mt-1">
                            <div class="yc-progress-fill" style=format!("width:{}%", goal.progress)></div>
                        </div>
                        {(!goal.milestones.is_empty()).then(||view!{<p>{format!("Milestone progress · {} of {}",goal.milestones.iter().filter(|m|m.completed).count(),goal.milestones.len())}</p>})}
                        <GoalConnections goal=goal.id refresh/>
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

#[component]
fn GoalConnections(goal: uuid::Uuid, refresh: RwSignal<u32>) -> impl IntoView {
    use yearcraft_shared::{GoalLinks, LinkChoices};
    let choices = RwSignal::new(None::<LinkChoices>);
    let tasks = RwSignal::new(Vec::<uuid::Uuid>::new());
    let project = RwSignal::new(String::new());
    let habit = RwSignal::new(String::new());
    let savings = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    Effect::new(move |_| {
        refresh.track();
        choices.set(None)
    });
    let open = move |_| {
        if choices.get_untracked().is_some() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        api::spawn(async move {
            if let Ok(data) = api::get_json::<LinkChoices>("/api/goal-links").await {
                if let Some(item) = data.plans.iter().find(|p| p.goal == goal) {
                    tasks.set(item.tasks.clone());
                    project.set(item.project.clone());
                    habit.set(item.habit.map(|id| id.to_string()).unwrap_or_default());
                    savings.set(item.savings.map(|id| id.to_string()).unwrap_or_default());
                    choices.set(Some(data));
                }
            } else {
                status.set("Could not load connections. Close and reopen to retry.".into())
            }
            busy.set(false);
        });
    };
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        let plan = GoalLinks {
            goal,
            project: project.get_untracked(),
            tasks: tasks.get_untracked(),
            habit: habit.get_untracked().parse().ok(),
            savings: savings.get_untracked().parse().ok(),
        };
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>("PUT", "/api/goal-links", &plan).await {
                Ok(_) => {
                    refresh.update(|n| *n += 1);
                    status.set("Connections saved. Review the updated plan in Insights.".into())
                }
                Err(e) => status.set(e.to_string()),
            }
            busy.set(false);
        });
    };
    view! {<details><summary on:click=open>"Plan connections"</summary>
    {move ||choices.get().map(|c|view!{
    <label>"Project name"<input maxlength="80" bind:value=project/></label>
    <fieldset><legend>"Tasks and their focus sessions"</legend>
    {c.tasks.into_iter().filter(|(id,_)|!c.plans.iter().any(|p|p.goal!=goal&&p.tasks.contains(id))).map(|(id,title)|view!{
    <label><input type="checkbox" prop:checked=move ||tasks.with(|v|v.contains(&id)) on:change=move |ev| tasks.update(|v|{v.retain(|i|*i!=id);if event_target_checked(&ev){v.push(id)}})/>{title}</label>
    }).collect_view()}</fieldset>
    <label>"Supporting habit"<select prop:value=habit on:change=move |ev|habit.set(event_target_value(&ev))><option value="">"None"</option>
    {c.habits.into_iter().map(|(id,title)|view!{<option value=id.to_string() selected=habit.get_untracked()==id.to_string()>{title}</option>}).collect_view()}</select></label>
    <label>"Funding goal"<select prop:value=savings on:change=move |ev|savings.set(event_target_value(&ev))><option value="">"None"</option>
    {c.savings.into_iter().map(|(id,title)|view!{<option value=id.to_string() selected=savings.get_untracked()==id.to_string()>{title}</option>}).collect_view()}</select></label>
    <button class="yc-btn" disabled=move ||busy.get() on:click=save>"Save connections"</button>
    })}
    <p role="status">{status}</p></details>}
}
#[component]
fn Projects(refresh: RwSignal<u32>) -> impl IntoView {
    use yearcraft_shared::{Portfolio, ProjectEdit};
    let data = RwSignal::new(None::<Portfolio>);
    let name = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let deadline = RwSignal::new(String::new());
    let markers = RwSignal::new(Vec::<uuid::Uuid>::new());
    let active = RwSignal::new(None::<uuid::Uuid>);
    let revision = RwSignal::new(0i64);
    let tasks = RwSignal::new(Vec::new());
    let archived = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let reset = move || {
        active.set(None);
        name.set(String::new());
        description.set(String::new());
        deadline.set(String::new());
        markers.set(vec![]);
        tasks.set(vec![]);
        revision.set(0);
        archived.set(false)
    };
    Effect::new(move |_| {
        let generation = refresh.get();
        api::spawn(async move {
            let response = api::get_json::<Portfolio>("/api/projects").await;
            if refresh.try_get_untracked() != Some(generation) {
                return;
            }
            match response {
                Ok(p) => data.set(Some(p)),
                Err(_) => status.set("Unable to load projects. Reload to retry.".into()),
            }
        });
    });
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let edit = ProjectEdit {
            description: description.get_untracked(),
            deadline: deadline.get_untracked().parse().ok(),
            markers: markers.get_untracked(),
            id: active.get_untracked(),
            revision: revision.get_untracked(),
            name: name.get_untracked(),
            tasks: tasks.get_untracked(),
            archived: archived.get_untracked(),
        };
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>("PUT", "/api/projects", &edit).await {
                Ok(_) => {
                    reset();
                    refresh.update(|n| *n += 1);
                    status.set("Project saved.".into())
                }
                Err(e) => status.set(e.to_string()),
            }
            busy.set(false)
        });
    };
    view! {<Card><details><summary>"Projects"</summary>
    <p class="yc-subtle">"Link a goal by entering its project name in Plan connections. Counts include linked goal tasks and direct assignments once each. Archiving keeps tasks and deadlines active."</p>
    {move ||data.get().map(|p|view!{
    {p.projects.into_iter().map(|item|{
    let label=format!("{}{} · {} of {} tasks complete",if item.archived{"Archived · "}else{""},item.name,item.completed,item.total);
    let title=format!("Edit project {}",item.name);
    let goals=item.goals.join(", ");
    let board=item.clone();
    view!{<div class="yc-row-between yc-mt-2"><div><span>{label}</span><p class="yc-subtle">{goals}</p></div>
    <button class="yc-btn yc-btn-sm" aria-label=title disabled=move ||busy.get() on:click=move |_|{
    description.set(item.description.clone());deadline.set(item.deadline.map(|d|d.to_string()).unwrap_or_default());markers.set(item.work.iter().filter(|t|t.milestone).map(|t|t.id).collect());
    active.set(Some(item.id));name.set(item.name.clone());tasks.set(item.tasks.clone());revision.set(item.revision);archived.set(item.archived);status.set(String::new())
    }>"Edit"</button></div><ProjectBoard project=board/>}
    }).collect_view()}
    })}
    <fieldset disabled=move ||busy.get()><legend>{move ||if active.get().is_some(){"Edit project"}else{"New project"}}</legend>
    <label>"Project title"<input class="yc-input" maxlength="80" bind:value=name/></label>
    <label>"Project description"<textarea class="yc-input" maxlength="2000" bind:value=description></textarea></label>
    <label>"Project deadline"<input class="yc-input" min="0001-01-01" max="9999-12-31" type="date" bind:value=deadline/></label>
    <details><summary>"Direct task assignments"</summary>
    {move ||data.get().map(|p|p.tasks.into_iter().filter(|(id,_)|!p.projects.iter().any(|pr|Some(pr.id)!=active.get()&&pr.tasks.contains(id))).map(|(id,title)|view!{
    <label><input type="checkbox" prop:checked=move ||tasks.with(|v|v.contains(&id)) on:change=move |ev|tasks.update(|v|{v.retain(|t|*t!=id);if event_target_checked(&ev){v.push(id)}else{markers.update(|list|list.retain(|m|*m!=id))}})/>{title.clone()}</label>
    <Show when=move ||tasks.with(|list|list.contains(&id))>
    <label><input type="checkbox" prop:checked=move ||markers.with(|list|list.contains(&id)) on:change=move |ev|markers.update(|list|{list.retain(|m|*m!=id);if event_target_checked(&ev){list.push(id)}})/>{format!("Mark {title} as milestone")}</label></Show>
    }).collect_view())}
    </details>
    <Show when=move ||active.get().is_some()><label><input type="checkbox" bind:checked=archived/>"Archived"</label>
    <button class="yc-btn" on:click=move |_|reset()>"Cancel edit"</button></Show>
    <button class="yc-btn yc-btn-primary" on:click=save>"Save project"</button></fieldset>
    <p role="status">{status}</p></details></Card>}
}

#[component]
fn ProjectBoard(project: yearcraft_shared::Project) -> impl IntoView {
    let minutes = project.work.iter().map(|t| t.minutes).sum::<i64>();
    let milestone_count = project.work.iter().filter(|t| t.milestone).count();
    let done = project
        .work
        .iter()
        .filter(|t| t.milestone && t.completed)
        .count();
    let mut timeline = project.work.clone();
    timeline.sort_by_key(|t| {
        let day = t
            .finished
            .map(|v| v.with_timezone(&chrono::Local).date_naive())
            .or(t.due);
        (day.is_none(), day)
    });
    let deadline = project.deadline;
    let rows = project.work;
    view! {<details><summary>{format!("Board and timeline · {}",project.name)}</summary>
    <p>{project.description}</p>
    <p>{deadline.map(|d|format!("Due {d} · "))}{format!("{minutes} min focused · {done} of {milestone_count} milestones complete")}</p>
    <p>"Update tasks in Today. Milestones are marked tasks, counted once."</p>
    {["Ready","Waiting","Done"].into_iter().enumerate().map(|(i,section)|{
    let group=rows.iter().filter(|t|if t.completed{i==2}else if t.blocked_by.is_some(){i==1}else{i==0}).collect::<Vec<_>>();
    view!{<details><summary>{format!("{section} ({})",group.len())}</summary>
    <ul>{group.into_iter().map(|t|view!{<li>
    {t.milestone.then_some("Milestone · ")}{t.title.clone()}
    {t.blocked_by.as_ref().filter(|_|!t.completed).map(|s|format!(" · needs {s}"))}
    {format!(" · {} min focused",t.minutes)}{t.estimate.map(|n|format!(" · {n} min estimated"))}
    </li>}).collect_view()}</ul></details>}
    }).collect_view()}
    <h3>"Timeline"</h3>
    <ol>{timeline.into_iter().map(|t|{
    let when=if t.completed{t.finished.map(|v|format!("Completed {}",v.with_timezone(&chrono::Local).date_naive())).unwrap_or_else(||"Done".into())}else{t.due.map(|d|format!("Due {d}")).unwrap_or_else(||"Unscheduled".into())};
    view!{<li>{when}" · "{t.title}{(!t.completed&&t.due.zip(deadline).is_some_and(|(d,end)|d>end)).then_some(" · after project deadline")}</li>}
    }).collect_view()}</ol>
    <a href="/Today.rs">"Open tasks"</a>
    </details>}
}
