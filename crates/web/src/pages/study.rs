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
    let course_link = RwSignal::new(String::new());
    let date = RwSignal::new(String::new());
    let until = RwSignal::new(String::new());
    let minutes = RwSignal::new(String::new());
    let goal = RwSignal::new(String::new());
    let request = RwSignal::new(None::<uuid::Uuid>);
    let saved = RwSignal::new(0u32);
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
                    if matches!(action, StudyChange::Log(_)) {
                        saved.update(|n| *n += 1)
                    }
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
            course_id: course_link.get().parse().ok(),
            id,
            title: title.get(),
            subject: course.get(),
            minutes: duration,
            goal: goal.get().parse().ok(),
            date: first,
            until: until.get().parse().ok(),
        })
    };
    view! {<Records queue goals busy submit message saved/><Card><details><summary>"Study and revision"</summary>
       <p>"Plan a topic as a task. Complete it in Today, then choose when to review. Focus Studio records time against each task."</p>
       <form on:submit=add><fieldset disabled=move ||busy.get()||queue.with(Option::is_none)>
       <legend>"New study task"</legend>
       <label>"Course record"<select aria-label="Course record" class="yc-select" bind:value=course_link>
    <option value="">"No course link"</option>{move ||queue.get().into_iter().flat_map(|q|q.records).filter(|r|r.kind=="Course").map(|r|view!{<option value=r.id.to_string() selected=move ||course_link.get()==r.id.to_string()>{r.title}</option>}).collect_view()}
    </select></label>
    <p>"Linked topics and reviews use the course project. Choose another goal to override the course goal."</p>
       <label>"Course or subject"<input class="yc-input" required maxlength="60" bind:value=course/></label>
       <label>"Topic"<input class="yc-input" required maxlength="200" bind:value=title/></label>
       <label>"Learning goal"<select aria-label="Learning goal" class="yc-select" on:change=move |e|goal.set(event_target_value(&e))>
       <option value="">"Course goal or independent study"</option>{move ||goals.get().into_iter().map(|g|view!{<option value=g.id.to_string()>{g.title}</option>}).collect_view()}
       </select></label>
       <label>"Study minutes"<input class="yc-input" type="number" min="1" max="1440" required bind:value=minutes/></label>
       <label>"First study date"<input class="yc-input" type="date" required bind:value=date/></label>
       <label>"Last review date (optional)"<input class="yc-input" type="date" min=date bind:value=until/></label>
       <button class="yc-btn" type="submit">"Create study task"</button>
       </fieldset></form>
       <p role="status">{message}</p>
       {move ||(queue.with(Option::is_none)&&message.get()!="Loading study tasks…").then(||view!{<button class="yc-btn" on:click=move |_|fetch()>"Retry loading study tasks"</button>})}
       <p class="yc-subtle">"Intervals are 1, 3, 7, 14, 30 and 60 days. Remembered advances one step, Hard goes back one and Again starts at one day. Two consecutive Hard ratings bring the next review forward to tomorrow. Reviews start from today and stop at your last review date. These are planning intervals, not a prediction of recall."</p>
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
       <p>{format!("{when} · {} min of recorded focus",t.minutes)}</p>
       {if t.completed{view!{<div>{choices}
       <button class="yc-btn" disabled=busy on:click=move |_|submit(StudyChange::Finish{id})>"Finish reviews"</button></div>}.into_any()}
       else{view!{<p>{t.due_date.filter(|d|*d<today).map(|_|"If the plan slipped, choose a new date in Today. ")}<a href="/Today.rs">"Open Today"</a></p>}.into_any()}}
       </article>}
       }).collect_view().into_any()
       })}
       </details></Card>}
}

#[component]
fn Records(
    queue: RwSignal<Option<StudyQueue>>,
    goals: ReadSignal<Vec<GoalItem>>,
    busy: RwSignal<bool>,
    submit: impl Fn(StudyChange) + Copy + Send + Sync + 'static,
    message: RwSignal<String>,
    saved: RwSignal<u32>,
) -> impl IntoView {
    use yearcraft_shared::study::{stages, Entry, Record, KINDS};
    let active = RwSignal::new(None::<Record>);
    let kind = RwSignal::new("Course".to_string());
    let title = RwSignal::new(String::new());
    let stage = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let date = RwSignal::new(String::new());
    let time = RwSignal::new(String::new());
    let project = RwSignal::new(String::new());
    let goal = RwSignal::new(String::new());
    let token = RwSignal::new(None);
    let reset = move || {
        active.set(None);
        title.set(String::new());
        kind.set("Course".into());
        note.set(String::new());
        stage.set(String::new());
        date.set(String::new());
        time.set(String::new());
        goal.set(String::new());
        project.set(String::new());
        token.set(None);
    };
    Effect::new(move |_| {
        if saved.get() > 0 {
            reset()
        }
    });
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let id = token.get_untracked().unwrap_or_else(uuid::Uuid::new_v4);
        token.set(Some(id));
        let entry = Entry {
            id,
            kind: kind.get(),
            title: title.get(),
            stage: stage.get(),
            note: note.get(),
            due: date.get().parse().ok(),
            time: time.get().parse().ok(),
            project_id: project.get().parse().ok(),
            goal_id: goal.get().parse().ok(),
            revision: active.with(|a| a.as_ref().map_or(0, |r| r.revision)),
        };
        if !entry.valid() {
            message.set("Choose a stage and add a date for scheduled steps.".into());
            return;
        }
        submit(StudyChange::Log(entry));
    };
    view! {<Card><details><summary>"Learning and career"</summary>
       <p>"Track a course, qualification or application. Add a date to create a task in Today and Calendar. Add a local time for a separate calendar reminder. Earlier tasks stay unchanged."</p>
       <form on:submit=save><fieldset disabled=move ||busy.get()||queue.with(Option::is_none)>
       <legend>{move ||if active.with(Option::is_some){"Add a step"}else{"New record"}}</legend>
       <label>"Record type"<select aria-label="Record type" class="yc-select" disabled=move ||active.with(Option::is_some) prop:value=kind on:change=move |e|{kind.set(event_target_value(&e));stage.set(String::new())}>
       {KINDS.into_iter().map(|k|view!{<option value=k>{k}</option>}).collect_view()}</select></label>
       <label>"Course, credential or role and employer"<input required class="yc-input" maxlength="140" disabled=move ||active.with(Option::is_some) bind:value=title/></label>
       <Show when=move ||active.with(Option::is_none)>
       <label>"Related goal"<select aria-label="Related goal" class="yc-select" bind:value=goal><option value="">"None"</option>
       {move || goals.get().into_iter().map(|g|view!{<option value=g.id.to_string()>{g.title}</option>}).collect_view()}</select></label>
       <label>"Related project"<select aria-label="Related project" class="yc-select" bind:value=project><option value="">"None"</option>
       {move ||queue.get().into_iter().flat_map(|q|q.projects).map(|(id,name)|view!{<option value=id.to_string()>{name}</option>}).collect_view()}</select></label>
       </Show>
       <label>"Stage"<select required class="yc-select" aria-label="Stage" bind:value=stage><option value="">"Choose stage"</option>
       {move ||stages(&kind.get()).iter().copied().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
       <label>"Step notes"<textarea class="yc-input" maxlength="500" bind:value=note/></label>
       <label>"Task date"<input type="date" class="yc-input" bind:value=date/></label>
       <label>"Reminder time"<input type="time" class="yc-input" bind:value=time/></label>
       <button class="yc-btn" type="submit">{move ||if date.get().is_empty(){"Save step"}else if time.get().is_empty(){"Save step and task"}else{"Save step, task and reminder"}}</button>
       <button type="button" class="yc-btn" on:click=move |_|reset()>"Clear form"</button></fieldset></form>
       <p role="status">{message}</p>
       {move ||queue.get().map(|q|{let today=q.today;
       if q.records.is_empty(){return view!{<p>"No records yet. Start with a course or an application."</p>}.into_any()}
       q.records.into_iter().map(|r|{
       let label=format!("{} · {}",r.kind,r.title);
       let add=format!("Update {}",r.title);
       let history=r.steps.iter().map(|s|{
       let due=s.due_date.map(|d|format!(" · {d} · {}",if s.completed==Some(true){"Done"}else if d<today{"Past due — review in Today"}else{"Open"})).unwrap_or_default();
       let reminder=s.event_date.zip(s.start_time).map(|(d,t)|format!(" · Reminder {d} {t}")).unwrap_or_default();
       view!{<li>{format!("{} · {}{due}{reminder} · {} min of recorded focus",s.recorded_on,s.stage,s.focused)}<p>{s.note.clone()}</p></li>}
       }).collect_view();
       let progress=(r.kind=="Course").then(||format!("{} of {} topics studied · {} completed reviews · {} min of recorded focus on topics and reviews",r.studied,r.topics,r.reviews,r.minutes));
    view!{<article><h3>{label}</h3>{progress.map(|s|view!{<p>{s}</p>})}<button class="yc-btn" disabled=busy on:click=move |_|{
       reset();kind.set(r.kind.clone());title.set(r.title.clone());token.set(Some(r.id));goal.set(r.goal_id.map(|v|v.to_string()).unwrap_or_default());project.set(r.project_id.map(|v|v.to_string()).unwrap_or_default());active.set(Some(r.clone()));message.set("Choose the next stage in the form above.".into());
       }>{add}</button><ol>{history}</ol></article>}
       }).collect_view().into_any()
       })}
       </details></Card>}
}
