use crate::{api, components::Card};
use leptos::prelude::*;
use yearcraft_shared::{
    study::{Recall, StudyChange, StudyQueue},
    GoalItem,
};

#[component]
pub fn Study(goals: ReadSignal<Vec<GoalItem>>, refresh: RwSignal<u32>) -> impl IntoView {
    let queue = RwSignal::new(None::<StudyQueue>);
    let message = RwSignal::new("Loading study tasks…".to_owned());
    let busy = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let course = RwSignal::new(String::new());
    let date = RwSignal::new(String::new());
    let until = RwSignal::new(String::new());
    let minutes = RwSignal::new(String::new());
    let goal = RwSignal::new(String::new());
    let request = RwSignal::new(None::<uuid::Uuid>);
    let fetch = move || {
        api::spawn(async move {
            match api::get_json::<StudyQueue>("/api/study").await {
                Ok(data) => {
                    if date.get_untracked().is_empty() {
                        date.set(data.today.to_string())
                    }
                    if queue.get_untracked().is_none() {
                        message.set(String::new())
                    }
                    queue.set(Some(data))
                }
                Err(e) => message.set(e),
            }
        })
    };
    Effect::new(move |_| fetch());
    let submit = move |action: StudyChange| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>("PUT", "/api/study", &action).await {
                Ok(_) => {
                    if matches!(action, StudyChange::Start { .. }) {
                        title.set(String::new());
                        request.set(None)
                    }
                    message.set("Study plan saved.".into());
                    fetch();
                    refresh.update(|n| *n += 1)
                }
                Err(e) => message.set(e),
            }
            busy.set(false)
        })
    };
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (Ok(first), Ok(duration)) = (date.get().parse(), minutes.get().parse()) else {
            message.set("Check date and minutes.".into());
            return;
        };
        let id = request.get_untracked().unwrap_or_else(uuid::Uuid::new_v4);
        request.set(Some(id));
        submit(StudyChange::Start {
            id,
            title: title.get(),
            subject: course.get(),
            minutes: duration,
            goal: goal.get().parse().ok(),
            date: first,
            until: until.get().parse().ok(),
        })
    };
    view! {<Card><details><summary>"Study and revision"</summary>
    <p>"Plan a topic as a task. Complete it in Today, then choose when to review. Focus Studio records time against each task."</p>
    <form on:submit=add><fieldset disabled=move ||busy.get()||queue.with(Option::is_none)>
    <legend>"New study task"</legend>
    <label>"Course or subject"<input class="yc-input" required maxlength="60" bind:value=course/></label>
    <label>"Topic"<input class="yc-input" required maxlength="200" bind:value=title/></label>
    <label>"Learning goal"<select aria-label="Learning goal" class="yc-select" on:change=move |e|goal.set(event_target_value(&e))>
    <option value="">"Independent study"</option>{move ||goals.get().into_iter().map(|g|view!{<option value=g.id.to_string()>{g.title}</option>}).collect_view()}
    </select></label>
    <label>"Study minutes"<input class="yc-input" type="number" min="1" max="1440" required bind:value=minutes/></label>
    <label>"First study date"<input class="yc-input" type="date" required bind:value=date/></label>
    <label>"Last review date (optional)"<input class="yc-input" type="date" min=date bind:value=until/></label>
    <button class="yc-btn" type="submit">"Create study task"</button>
    </fieldset></form>
    <p role="status">{message}</p>
    {move ||(queue.with(Option::is_none)&&message.get()!="Loading study tasks…").then(||view!{<button class="yc-btn" on:click=move |_|fetch()>"Retry loading study tasks"</button>})}
    <p class="yc-subtle">"Intervals are 1, 3, 7, 14, 30 and 60 days. Remembered advances one step, Hard goes back one and Again starts at one day. Reviews start from today and stop at your last review date. These are planning intervals, not a prediction of recall."</p>
    {move ||queue.get().map(|q|{
    let today=q.today;
    if q.topics.is_empty(){return view!{<p>"No topics awaiting study or review."</p>}.into_any()}
    q.topics.into_iter().map(|t|{
    let id=t.id;
    let when=t.due_date.map(|d|d.to_string()).unwrap_or_else(||"Inbox".into());
    let choices=[(Recall::Again,"Again"),(Recall::Hard,"Hard"),(Recall::Remembered,"Remembered")].into_iter().filter_map(|(rating,name)|t.next(today,rating).map(|(_,due)|view!{
    <button class="yc-btn" disabled=busy on:click=move |_|submit(StudyChange::Review{id,rating,due})>{format!("{name} · schedule {due}")}</button>
    })).collect_view();
    view!{<article>
    <h3>{t.category}" · "{t.title}</h3>
    <p>{format!("{when} · {} min focused",t.minutes)}</p>
    {if t.completed{view!{<div>{choices}
    <button class="yc-btn" disabled=busy on:click=move |_|submit(StudyChange::Finish{id})>"Finish reviews"</button></div>}.into_any()}
    else{view!{<p>{t.due_date.filter(|d|*d<today).map(|_|"If the plan slipped, choose a new date in Today. ")}<a href="/Today.rs">"Open Today"</a></p>}.into_any()}}
    </article>}
    }).collect_view().into_any()
    })}
    </details></Card>}
}
