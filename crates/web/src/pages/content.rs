//! Content Planner page — 4-column Kanban board and quick idea capture.

use super::{CreateContentBody, StatusBody};
use crate::{api, AuthState};
use leptos::prelude::*;
use yearcraft_shared::ContentItem;
#[component]
pub fn ContentPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let (items, set_items) = signal(Vec::<ContentItem>::new());
    let (title, set_title) = signal(String::new());
    let (platform, set_platform) = signal("YouTube".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) = api::get_json::<Vec<ContentItem>>("/api/content").await {
                    set_items.set(list);
                }
            });
        }
    });

    let add_item = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let t = title.get().trim().to_string();
        if t.is_empty() {
            return;
        }
        let plat = platform.get();
        api::spawn(async move {
            let body = CreateContentBody {
                title: t,
                platform: plat,
                status: Some("idea".into()),
            };
            match api::send_json::<_, ContentItem>("POST", "/api/content", &body).await {
                Ok(c) => {
                    set_items.update(|l| l.insert(0, c));
                    set_title.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    let columns = [
        ("idea", "Ideas"),
        ("draft", "Drafts"),
        ("scheduled", "Scheduled"),
        ("published", "Published"),
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Studio"</div>
                <h1>"Content Planner"</h1>
            </div>
            <form class="yc-inline-form" on:submit=add_item>
                <input type="text" class="yc-input" placeholder="Capture an idea..." prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                <select class="yc-select" on:change=move |ev| set_platform.set(event_target_value(&ev))>
                    <option>"YouTube"</option>
                    <option>"Instagram"</option>
                    <option>"TikTok"</option>
                    <option>"Blog"</option>
                    <option>"Newsletter"</option>
                    <option>"LinkedIn"</option>
                </select>
                <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
            </form>
        </header>

        <div class="yc-kanban">
            {columns.into_iter().map(|(status_key, heading)| view! {
                <div class="yc-kanban-col">
                    <div class="yc-row-between">
                        <span class="yc-eyebrow">{heading}</span>
                        <span class="yc-subtle yc-num">{move || items.get().iter().filter(|x| x.status.eq_ignore_ascii_case(status_key)).count()}</span>
                    </div>
                    <For
                        each={move || {
                            items
                                .get()
                                .into_iter()
                                .filter(|x| x.status.eq_ignore_ascii_case(status_key))
                                .collect::<Vec<_>>()
                        }}
                        key=|x| (x.id, x.status.clone())
                        let:item
                    >
                        <div class="yc-kanban-card">
                            <div class="yc-row-between">
                                <span class="yc-badge">{item.platform.clone()}</span>
                                <button type="button" class="yc-icon-btn" on:click=move |_| {
                                    let cid = item.id;
                                    api::spawn(async move {
                                        if api::send_empty("DELETE", &format!("/api/content/{cid}")).await.is_ok() {
                                            set_items.update(|l| l.retain(|x| x.id != cid));
                                        }
                                    });
                                }>"Ã—"</button>
                            </div>
                            <div style="font-weight:500;font-size:0.89rem">{item.title.clone()}</div>
                            <button type="button" class="yc-btn yc-btn-sm" on:click=move |_| {
                                let cid = item.id;
                                let next = match item.status.as_str() {
                                    "idea" => "draft",
                                    "draft" => "scheduled",
                                    "scheduled" => "published",
                                    _ => "idea",
                                }.to_string();
                                api::spawn(async move {
                                    if api::send_json::<_, serde_json::Value>("PATCH", &format!("/api/content/{cid}"), &StatusBody { status: next.clone() }).await.is_ok() {
                                        set_items.update(|l| { if let Some(x) = l.iter_mut().find(|i| i.id == cid) { x.status = next; } });
                                    }
                                });
                            }>
                                {match status_key {
                                    "idea" => "Move to Draft â†’",
                                    "draft" => "Schedule â†’",
                                    "scheduled" => "Publish â†’",
                                    _ => "Reopen",
                                }}
                            </button>
                        </div>
                    </For>
                </div>
            }).collect_view()}
        </div>
    }
}
