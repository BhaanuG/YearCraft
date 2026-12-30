//! Content Planner page — 4-column Kanban board and quick idea capture.

use super::{CreateContentBody, StatusBody};
use crate::{api, components::Card, AuthState};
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
                <div class="yc-eyebrow">"Life & Studio"</div>
                <h1>"Content Planner"</h1>
                <p class="yc-muted yc-mt-1">"Capture ideas and move each piece calmly from draft to published."</p>
            </div>
        </header>

        <div class="yc-kpi-grid">
            {columns.into_iter().map(|(status_key, heading)| view! {
                <div class="yc-card yc-card-tight">
                    <div class="yc-eyebrow">{heading}</div>
                    <div class="yc-kpi-value">{move || items.get().iter().filter(|x| x.status.eq_ignore_ascii_case(status_key)).count()}</div>
                </div>
            }).collect_view()}
        </div>

        <Card class="yc-mt-2">
            <div class="yc-card-head">
                <h2>"Capture an idea"</h2>
            </div>
            <form class="yc-content-form" on:submit=add_item>
                <div class="yc-field">
                    <label for="content-field-1">"Title"</label>
                    <input id="content-field-1" type="text" class="yc-input" placeholder="e.g. Year in review video script" prop:value=title on:input=move |ev| set_title.set(event_target_value(&ev))/>
                </div>
                <div class="yc-field">
                    <label for="content-field-2">"Platform"</label>
                    <select id="content-field-2" class="yc-select" on:change=move |ev| set_platform.set(event_target_value(&ev))>
                        <option>"YouTube"</option>
                        <option>"Instagram"</option>
                        <option>"TikTok"</option>
                        <option>"Blog"</option>
                        <option>"Newsletter"</option>
                        <option>"LinkedIn"</option>
                    </select>
                </div>
                <button type="submit" class="yc-btn yc-btn-primary">"Add idea"</button>
            </form>
        </Card>

        <div class="yc-kanban yc-mt-2">
            {columns.into_iter().map(|(status_key, heading)| view! {
                <div class="yc-kanban-col">
                    <div class="yc-row-between yc-kanban-head">
                        <span class="yc-eyebrow">{heading}</span>
                        <span class="yc-badge yc-num">{move || items.get().iter().filter(|x| x.status.eq_ignore_ascii_case(status_key)).count()}</span>
                    </div>
                    <Show
                        when=move || items.get().iter().any(|x| x.status.eq_ignore_ascii_case(status_key))
                        fallback=|| view! {
                            <div class="yc-kanban-empty">"Nothing here yet"</div>
                        }
                    >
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
                                <div class="yc-row-between" style="gap:8px">
                                    <span class="yc-badge">{item.platform.clone()}</span>
                                    <button type="button" class="yc-icon-btn" aria-label="Delete item" on:click=move |_| {
                                        let cid = item.id;
                                        api::spawn(async move {
                                            if api::send_empty("DELETE", &format!("/api/content/{cid}")).await.is_ok() {
                                                set_items.update(|l| l.retain(|x| x.id != cid));
                                            }
                                        });
                                    }>"×"</button>
                                </div>
                                <div class="yc-kanban-title">{item.title.clone()}</div>
                                <button type="button" class="yc-btn yc-btn-sm yc-btn-full" on:click=move |_| {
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
                                        "idea" => "Move to Draft →",
                                        "draft" => "Schedule →",
                                        "scheduled" => "Publish →",
                                        _ => "Reopen",
                                    }}
                                </button>
                            </div>
                        </For>
                    </Show>
                </div>
            }).collect_view()}
        </div>
    }
}
