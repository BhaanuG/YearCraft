//! Vision Board page — masonry inspiration canvas.

use super::CreateVisionBody;
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::VisionBoardItem;
#[component]
pub fn VisionBoardPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let goals = RwSignal::new(Vec::<yearcraft_shared::GoalItem>::new());
    let (cards, set_cards) = signal(Vec::<VisionBoardItem>::new());
    let (composer_open, set_composer_open) = signal(false);
    let (title, set_title) = signal(String::new());
    let (note, set_note) = signal(String::new());
    let (img_url, set_img_url) = signal(String::new());
    let image_input = NodeRef::<leptos::html::Input>::new();
    let saving = RwSignal::new(false);

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                match api::get_json::<Vec<VisionBoardItem>>("/api/vision-board").await {
                    Ok(list) => set_cards.set(list),
                    Err(e) => auth.show_toast(e),
                }
                match api::get_json::<Vec<yearcraft_shared::GoalItem>>("/api/goals").await {
                    Ok(rows) => goals.set(rows),
                    Err(e) => auth.show_toast(e),
                }
            });
        }
    });

    let add_card = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let n = note.get().trim().to_string();
        let raw_url = img_url.get().trim().to_string();
        let img = if raw_url.is_empty() {
            None
        } else {
            Some(raw_url)
        };
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        saving.set(true);
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            let img = if api::local_mode() {
                let file = image_input
                    .get_untracked()
                    .and_then(|el| el.files())
                    .and_then(|files| files.get(0));
                let result = match file {
                    Some(file) => crate::vault_store::vision_image(file)
                        .await
                        .map(|v| v.as_string()),
                    None => Ok(None),
                };
                if stamp != crate::vault_store::epoch() || saving.try_get_untracked() != Some(true)
                {
                    return;
                }
                match result {
                    Ok(image) => image,
                    Err(_) => {
                        saving.set(false);
                        auth.show_toast("Choose a readable PNG, JPEG or WebP image up to 1.5 MB.");
                        return;
                    }
                }
            } else {
                img
            };
            let body = CreateVisionBody {
                title: t,
                note: n,
                image_url: img,
            };
            let result =
                api::send_json::<_, VisionBoardItem>("POST", "/api/vision-board", &body).await;
            if saving.try_set(false).is_some() {
                return;
            }
            match result {
                Ok(c) => {
                    set_cards.update(|l| l.insert(0, c));
                    set_title.set(String::new());
                    set_note.set(String::new());
                    set_img_url.set(String::new());
                    set_composer_open.set(false);
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Life & Studio"</div>
                <h1>"Vision Board"</h1>
                <p class="yc-muted yc-mt-1">"Pin affirmations, places, and images that remind you what you are building toward."</p>
            </div>
            <div class="yc-row">
                <span class="yc-badge yc-num">{move || {
                    let n = cards.get().len();
                    if n == 1 { "1 card".to_string() } else { format!("{n} cards") }
                }}</span>
                <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_composer_open.update(|o| *o = !*o)>
                    {move || if composer_open.get() { "Close composer" } else { "+ Add card" }}
                </button>
            </div>
        </header>

        <details><summary>"Goal and milestone timeline"</summary>
        {move ||{
         let mut history=Vec::new();
         for goal in goals.get(){
          if let Some(d)=goal.completed_at.filter(|_|goal.progress==100){history.push((d,goal.id,goal.title.clone()));}
          for m in goal.milestones{
           if let Some(d)=m.completed_at.filter(|_|m.completed){history.push((d,goal.id,format!("{} · {}",goal.title,m.title)));}
          }
         }
         history.sort_by_key(|row|std::cmp::Reverse(row.0));
         if history.is_empty(){return view!{<p>"Completed goals and milestones with recorded dates will appear here."</p>}.into_any()}
         view!{<ol>{history.into_iter().map(|(d,id,label)|view!{<li>{d.with_timezone(&chrono::Local).format("%d %b %Y").to_string()}" · "<a href=format!("/Goals/{id}")>{label}</a></li>}).collect_view()}</ol>}.into_any()
        }}
        </details>
        <Show when=move || composer_open.get()>
            <Card class="yc-mt-2">
                <div class="yc-card-head">
                    <h2>"Pin a new vision card"</h2>
                </div>
                <form class="yc-stack" style="gap:12px" on:submit=add_card>
                    <label class="yc-field">
                        <span>"Title"</span>
                        <input type="text" class="yc-input" placeholder="e.g. Morning runs by the sea" required prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                    </label>
                    <label class="yc-field">
                        <span>"Affirmation or note"</span>
                        <textarea class="yc-textarea" rows="2" placeholder="Why this matters to you..." prop:value=note on:input=move |ev| set_note.set(event_target_value(&ev))></textarea>
                    </label>
                    <Show when=api::local_mode fallback=move ||view!{<label class="yc-field">
                        <span>"Image URL (optional)"</span>
                        <input type="url" class="yc-input" placeholder="https://..." prop:value=img_url on:input=move |ev| set_img_url.set(event_target_value(&ev))/>
                    </label>}>
                        <label class="yc-field"><span>"Image from device (optional)"</span>
                            <input type="file" node_ref=image_input accept="image/png,image/jpeg,image/webp" disabled=saving/>
                        </label>
                    </Show>
                    <div class="yc-row" style="gap:8px">
                        <button type="submit" class="yc-btn yc-btn-primary" disabled=saving>"Pin to board"</button>
                        <button type="button" class="yc-btn yc-btn-ghost" on:click=move |_| set_composer_open.set(false)>"Cancel"</button>
                    </div>
                </form>
            </Card>
        </Show>

        <Show
            when=move || !cards.get().is_empty()
            fallback=move || view! {
                <Card class="yc-mt-2">
                    <div class="yc-library-empty">
                        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <rect x="3" y="3" width="7" height="9" rx="1"/>
                            <rect x="14" y="3" width="7" height="5" rx="1"/>
                            <rect x="14" y="12" width="7" height="9" rx="1"/>
                            <rect x="3" y="16" width="7" height="5" rx="1"/>
                        </svg>
                        <div class="yc-library-empty-title">"Start your vision board"</div>
                        <div class="yc-subtle">"Click + Add card above to pin your first goal, affirmation, or image."</div>
                    </div>
                </Card>
            }
        >
            <div class="yc-masonry yc-mt-2">
                <For each=move || cards.get() key=|c| (c.id,c.goal_id) let:c>
                    <article class="yc-vision-card">
                        {if let Some(url) = c.image_url.clone().filter(|u| !u.is_empty()) {
                            if api::local_mode() && !yearcraft_shared::validation::local_card_image(&url){
                                view!{<span class="yc-subtle">"External image hidden for privacy."</span>}.into_any()
                            }else{
                                view! { <img referrerpolicy="no-referrer" src=url alt=c.title.clone() class="yc-vision-img"/> }.into_any()
                            }
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                        <div class="yc-vision-body">
                            <div class="yc-row-between" style="align-items:flex-start;gap:8px">
                                <h3 style="min-width:0;overflow-wrap:anywhere">{c.title.clone()}</h3>
                                <button type="button" class="yc-icon-btn" aria-label="Remove card" style="flex-shrink:0" on:click=move |_| {
                                    let cid = c.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/vision-board/{cid}")).await.is_ok() {
                                            set_cards.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"×"</button>
                            </div>
                            <VisionGoal id=c.id current=c.goal_id goals set_cards/>
                            {if !c.note.trim().is_empty() {
                                view! { <p class="yc-vision-quote">{format!("“{}”", c.note.trim())}</p> }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                        </div>
                    </article>
                </For>
            </div>
        </Show>
    }
}

#[component]
fn VisionGoal(
    id: uuid::Uuid,
    current: Option<uuid::Uuid>,
    goals: RwSignal<Vec<yearcraft_shared::GoalItem>>,
    set_cards: WriteSignal<Vec<VisionBoardItem>>,
) -> impl IntoView {
    let choice = RwSignal::new(current);
    let busy = RwSignal::new(false);
    let auth = expect_context::<AuthState>();
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let goal = choice.get_untracked();
        api::spawn(async move {
            let body = yearcraft_shared::VisionLink {
                previous: current,
                goal,
            };
            let result = api::send_json::<_, serde_json::Value>(
                "PATCH",
                &format!("/api/vision-board/{id}"),
                &body,
            )
            .await;
            busy.set(false);
            match result {
                Ok(_) => set_cards.update(|items| {
                    if let Some(card) = items.iter_mut().find(|c| c.id == id) {
                        card.goal_id = goal
                    }
                }),
                Err(e) => auth.show_toast(e),
            }
        })
    };
    view! {
    {move ||goals.get().into_iter().find(|g|Some(g.id)==current).map(|g|{
    let count=g.milestones.iter().filter(|m|m.completed).count();
    view!{<p><a href=format!("/Goals/{}",g.id)>{g.title}</a>{format!(" · {}% recorded · {count}/{} milestones",g.progress,g.milestones.len())}</p>}
    })}
    <details><summary>"Connect a goal"</summary>
    <label>"Linked goal"<select aria-label="Linked goal" class="yc-select" disabled=busy on:change=move |ev|choice.set(event_target_value(&ev).parse().ok())>
    <option value="">"No linked goal"</option>
    {move ||goals.get().into_iter().map(|g|view!{<option value=g.id.to_string() selected=Some(g.id)==current>{g.title}</option>}).collect_view()}
    </select></label>
    <button class="yc-btn" disabled=move ||busy.get()||choice.get()==current on:click=save>"Save goal link"</button></details>
    }
}
