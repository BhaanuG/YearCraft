//! Vision Board page — masonry inspiration canvas.

use super::CreateVisionBody;
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use yearcraft_shared::VisionBoardItem;
#[component]
pub fn VisionBoardPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (cards, set_cards) = signal(Vec::<VisionBoardItem>::new());
    let (composer_open, set_composer_open) = signal(false);
    let (title, set_title) = signal(String::new());
    let (note, set_note) = signal(String::new());
    let (img_url, set_img_url) = signal(String::new());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<VisionBoardItem>>("/api/vision-board").await {
                    set_cards.set(list);
                }
            });
        }
    });

    let add_card = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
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
        api::spawn(async move {
            let body = CreateVisionBody {
                title: t,
                note: n,
                image_url: img,
            };
            match api::send_json::<_, VisionBoardItem>("POST", "/api/vision-board", &body).await {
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
                <div class="yc-eyebrow">"Inspiration"</div>
                <h1>"Vision Board"</h1>
            </div>
            <button type="button" class="yc-btn yc-btn-primary" on:click=move |_| set_composer_open.update(|o| *o = !*o)>
                {move || if composer_open.get() { "Close" } else { "+ Add card" }}
            </button>
        </header>

        <Show when=move || composer_open.get()>
            <Card>
                <form class="yc-stack" on:submit=add_card>
                    <input type="text" class="yc-input" placeholder="Title (e.g. Morning runs by the sea)" prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                    <textarea class="yc-textarea" rows="2" placeholder="Affirmation or why this matters..." prop:value=note on:input=move |ev| set_note.set(event_target_value(&ev))></textarea>
                    <input type="url" class="yc-input" placeholder="Optional https:// image URL" prop:value=img_url on:input=move |ev| set_img_url.set(event_target_value(&ev))/>
                    <div class="yc-row">
                        <button type="submit" class="yc-btn yc-btn-primary">"Pin to board"</button>
                    </div>
                </form>
            </Card>
        </Show>

        <Show
            when=move || !cards.get().is_empty()
            fallback=|| view! {
                <div class="yc-empty" style="padding:56px 24px">
                    <div class="yc-empty-title">"Your visual compass for 2027"</div>
                    "Pin affirmations, places, and images that remind you what you're building toward."
                </div>
            }
        >
            <div class="yc-masonry">
                <For each=move || cards.get() key=|c| c.id let:c>
                    <article class="yc-vision-card">
                        {if let Some(url) = c.image_url.clone().filter(|u| !u.is_empty()) {
                            view! { <img src=url alt=c.title.clone() class="yc-vision-img"/> }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                        <div class="yc-vision-body">
                            <div class="yc-row-between">
                                <h3>{c.title.clone()}</h3>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let cid = c.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/vision-board/{cid}")).await.is_ok() {
                                            set_cards.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"Ã—"</button>
                            </div>
                            {if !c.note.trim().is_empty() {
                                view! { <p class="yc-vision-quote">{format!("â€œ{}â€", c.note.trim())}</p> }.into_any()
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
