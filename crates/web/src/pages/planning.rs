use crate::{api, AuthState};
use leptos::prelude::*;
use yearcraft_shared::planning::*;

#[component]
pub fn Planner(full: bool, reload: RwSignal<u64>, essential: RwSignal<bool>) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let data = RwSignal::new(None::<DayPlan>);
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let adaptive = RwSignal::new(true);
    let alerts = RwSignal::new(true);
    let push = RwSignal::new(false);
    let start = RwSignal::new(String::new());
    let end = RwSignal::new(String::new());
    Effect::new(move |_| {
        let generation = reload.get();
        let owner = auth.user_id.get();
        data.set(None);
        if owner.is_none() {
            return;
        }
        api::spawn(async move {
            let response = api::get_json::<DayPlan>("/api/day-plan").await;
            if reload.try_get_untracked() != Some(generation)
                || auth.user_id.get_untracked() != owner
            {
                return;
            }
            match response {
                Ok(plan) => {
                    let o = &plan.options;
                    adaptive.set(o.adaptive);
                    alerts.set(o.alerts);
                    push.set(o.push);
                    start.set(o.quiet_start.to_string());
                    end.set(o.quiet_end.to_string());
                    data.set(Some(plan))
                }
                Err(e) => message.set(e.to_string()),
            }
        });
    });
    let save = move |action: PlanChange| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let owner = auth.user_id.get_untracked();
        api::spawn(async move {
            let result =
                api::send_json::<_, serde_json::Value>("PUT", "/api/day-plan", &action).await;
            if busy.try_set(false).is_some() || auth.user_id.get_untracked() != owner {
                return;
            }
            match result {
                Ok(_) => {
                    message.set("Saved.".into());
                    reload.update(|v| *v += 1)
                }
                Err(e) => message.set(e.to_string()),
            }
        });
    };
    let preferences = move |_| {
        let (Ok(quiet_start), Ok(quiet_end)) =
            (start.get_untracked().parse(), end.get_untracked().parse())
        else {
            message.set("Enter hours from 0 to 23.".into());
            return;
        };
        save(PlanChange::Options(Options {
            quiet_start,
            quiet_end,
            adaptive: adaptive.get_untracked(),
            alerts: alerts.get_untracked(),
            push: push.get_untracked(),
        }))
    };
    view! {
    <section aria-label="Personal planning" class="yc-stack yc-mt-2">
    <p role="status">{message}</p>
    {move ||data.get().map(|plan|{
    let unread=plan.notices.iter().filter(|n|n.active&&!n.read&&!n.waiting).count();
    let lines=plan.brief;
    let today=plan.today;
    view!{
    <div class="yc-row-between"><h3>{format!("Today · {}",today.format("%a %d %b"))}</h3><label><input type="checkbox" bind:checked=essential/>"Essentials only"</label></div>
    {move ||lines.iter().take(if essential.get(){2}else{6}).cloned().map(|line|view!{<p>{line}</p>}).collect_view()}
    <p class="yc-subtle">{plan.today_free.map(|n|format!("{n} unbooked minutes left within saved hours, after breaks."))}</p>
    {(plan.options.alerts&&!plan.quiet&&unread>0).then(||view!{<a href="/Insights.rs#notices">{format!("{unread} planning updates")}</a>})}
    }
    })}
    <Show when=move ||full&&!essential.get()>
    <details id="notices"><summary>"Notifications & preferences"</summary>
    <p class="yc-subtle">"Quiet hours use your saved timezone. Equal hours disable quiet time. Push requires an existing browser subscription and an active server. Suspended hosting can delay delivery."</p>
    <fieldset disabled=move ||busy.get()>
    <label><input type="checkbox" bind:checked=alerts/>"Planning alerts"</label>
    <label><input type="checkbox" bind:checked=push/>"Send private push notices to subscribed devices"</label>
    <div class="yc-row" style="flex-wrap:wrap">
    <label>"Quiet from (0–23)"<input class="yc-input" type="number" min="0" max="23" bind:value=start/></label>
    <label>"Until (0–23)"<input class="yc-input" type="number" min="0" max="23" bind:value=end/></label></div>
    <label><input type="checkbox" bind:checked=adaptive/>"Personalize suggestion order and focus patterns"</label>
    <p class="yc-subtle">"Within equal urgency, after three decisions in 90 days, accepted or edited actions add one, completed tasks or milestones add two, dismissals subtract two and snoozes subtract one. Weights stop at ±5. Reset excludes earlier activity from these preferences and keeps your records."</p>
    <button class="yc-btn" on:click=preferences>"Save planning preferences"</button>
    <button class="yc-btn" on:click=move |_|save(PlanChange::Reset)>"Reset personalization"</button>
    </fieldset>
    {move ||data.get().map(|d|view!{
    <p>{if d.quiet{"Quiet hours · history only"}else{"Notification history"}}</p>
    {d.notices.into_iter().map(|n|{let id=n.id;view!{
    <div class="yc-mt-2"><p>{format!("{} · {} · {}",n.date,n.title,if n.read{"Read"}else if !n.active{"Past"}else if n.waiting{"Later"}else{"Unread"})}</p>
    {(!n.read&&n.active).then(||view!{<button class="yc-btn" on:click=move |_|save(PlanChange::Read(id))>"Mark read"</button>
    {(!n.waiting).then(||view!{<button class="yc-btn" on:click=move |_|save(PlanChange::Later(id))>"Remind in 24 hours"</button>})}})}
    </div>}}).collect_view()}
    <h3>"Recent outcomes"</h3>
    {d.outcomes.into_iter().map(|line|view!{<p>{line}</p>}).collect_view()}
    })}
    </details>
    <details><summary>"Compare time plans"</summary>
    {move ||data.get().map(|d|view!{<Simulation plan=d/>})}</details>
    <details><summary>"Review archive & reflections"</summary>
    <p>{if api::local_mode() {"Closed periods in your saved timezone. Totals update when records or consent change. Focus excludes breaks. Estimate errors use current estimates and focus logged by completion. Private reflections stay in the vault."} else {"Closed periods in your saved timezone. Counts reflect recorded activity at review time. Focus excludes breaks. Withdrawing scheduling consent removes these reviews and their reflections. Export a copy first."}}</p>
    {move ||data.get().map(|d|{
    if d.reviews.is_empty(){return view!{<p>"No saved reviews yet."</p>}.into_any()}
    d.reviews.into_iter().map(|r|{
    let text=RwSignal::new(r.reflection.clone());
    let period=r.period.clone();let starts_on=r.starts_on;
    let summary=format!("{} · {} through {}",period,starts_on,r.ends_before.pred_opt().unwrap_or(r.ends_before));
    let mut report=format!("{}\n{} tasks completed · {} focus minutes",summary,r.completed_tasks,r.focus_minutes);
    if let Some(n)=r.milestones{report.push_str(&format!("\n{n} milestones completed"))}
    for (key,v) in &r.details{report.push_str(&format!("\n{key} · {v}"))}
    let advice=if r.details.get("Due in period and still open").is_some_and(|n|n!="0"){"Pick one unfinished responsibility, check what blocks it and reserve a short block before adding new work."}else{"Review your next deadline and decide which task deserves the first open block."};
    report.push_str(&format!("\n{advice}"));
    let export=report.clone();
    view!{<details><summary>{summary}</summary><p style="white-space:pre-line">{report}</p>
    <label>"Reflection"<textarea class="yc-input" maxlength="4000" bind:value=text></textarea></label>
    <button class="yc-btn" on:click=move |_|save(PlanChange::Reflect{period:period.clone(),starts_on,text:text.get_untracked()})>"Save reflection"</button>
    <a download=format!("review-{starts_on}.txt") href=move ||download(&format!("{export}\n{}",text.get()))>"Export text"</a></details>}
    }).collect_view().into_any()
    })}
    </details>
    </Show></section>}
}
fn download(s: &str) -> String {
    use std::fmt::Write;
    let mut url = String::from("data:text/plain;charset=utf-8,");
    for b in s.bytes() {
        let _ = write!(url, "%{b:02X}");
    }
    url
}
#[component]
fn Simulation(plan: DayPlan) -> impl IntoView {
    let Some(available) = plan.week_free else {
        return view! {<a href="/Today.rs">"Set working hours in Today to compare plans."</a>}
            .into_any();
    };
    let days = RwSignal::new("7".to_string());
    let study = RwSignal::new("0".to_string());
    let hours = RwSignal::new("0".to_string());
    let repeats = RwSignal::new("0".to_string());
    let minutes = RwSignal::new("0".to_string());
    let effort = RwSignal::new("0".to_string());
    let selected = RwSignal::new(String::new());
    let options = plan.targets.clone();
    let committed = plan.workload;
    let unknown = plan.unknown;
    view!{
 <p>{format!("Read-only preview. Repeat the next seven days’ {available} free minutes each week. All open work has {committed} estimated minutes left and {unknown} missing estimates. Booked work may already cover some estimates. Timing and prerequisites can limit fit.")}</p>
 <label>"Work to compare"<select class="yc-select" bind:value=selected><option value="">"All responsibilities"</option>{options.into_iter().enumerate().map(|(n,(s,_,_))|view!{<option value=n.to_string()>{s}</option>}).collect_view()}</select></label>
 <div class="yc-row" style="flex-wrap:wrap;gap:12px">
 <label>"Days to deadline"<input class="yc-input" type="number" min="1" max="365" bind:value=days/></label>
 <label>"Extra study minutes daily"<input class="yc-input" type="number" min="0" bind:value=study/></label>
 <label>"Change in weekly available minutes"<input class="yc-input" type="number" bind:value=hours/></label>
 <label>"Habit days per week"<input class="yc-input" type="number" min="0" max="7" bind:value=repeats/></label>
 <label>"Minutes each time"<input class="yc-input" type="number" min="0" bind:value=minutes/></label>
 <label>"Additional project minutes"<input class="yc-input" type="number" min="0" bind:value=effort/></label>
 </div>
 <p role="status">{move ||{
 let parse=|x:RwSignal<String>|x.get().parse::<i64>().unwrap_or(i64::MIN);
 let n=parse(days);
 let Some((base,new))=scenario(available,committed,n,parse(study),parse(hours),(parse(repeats),parse(minutes)),parse(effort)) else{return "Check the time and frequency values.".to_string()};
 let context=selected.get().parse::<usize>().ok().and_then(|i|plan.targets.get(i)).map(|(label,m,u)|match (*m,*u){
     (0,1)=>format!("{label} has one task without an estimate. Its time is missing from the total. "),
     (0,_)=>format!("{label} has {u} tasks without estimates. Their time is missing from the total. "),
     (_,0)=>format!("{label} has {m} estimated minutes remaining, included once. "),
     _=>format!("{label} has {m} estimated minutes remaining, included once. Tasks without estimates ({u}) need additional time. "),
 }).unwrap_or_default();
 format!("{context}Remaining minutes after all work · current {base} · simulated {new}. Negative means more time is needed. Extra study totals {} minutes.",n*parse(study))
 }}</p>
 }.into_any()
}
