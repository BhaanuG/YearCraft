//! Year in Dots page — annual reflection poster grouped by month with day-number header.

use crate::{api, components::Card, AuthState};
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use std::collections::BTreeMap;
use yearcraft_shared::{calc::build_year_dots, DailyMood, MoodLevel, UpsertMoodRequest};

#[component]
pub fn YearInDotsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let year = RwSignal::new(super::today_naive().year().clamp(2000, 2100));
    let busy = RwSignal::new(true);
    let error = RwSignal::new(false);
    let (mood_map, set_mood_map) = signal(BTreeMap::<NaiveDate, MoodLevel>::new());
    let (selected_dot, set_selected_dot) = signal(Option::<(NaiveDate, Option<MoodLevel>)>::None);

    Effect::new(move |_| {
        let requested = year.get();
        set_mood_map.set(BTreeMap::new());
        set_selected_dot.set(None);
        if let Some(owner) = auth.user_id.get() {
            busy.set(true);
            error.set(false);
            api::spawn(async move {
                let response =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={requested}")).await;
                if year.try_get_untracked() != Some(requested)
                    || auth.user_id.get_untracked() != Some(owner)
                {
                    return;
                }
                match response {
                    Ok(list) => {
                        set_mood_map.set(list.into_iter().map(|m| (m.logged_on, m.mood)).collect())
                    }
                    Err(_) => error.set(true),
                }
                busy.set(false);
            });
        }
    });

    let month_names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Annual Reflection"</div>
                <h1>"Year in Dots · "{year}</h1>
            </div>
            <div class="yc-row">
                {MoodLevel::ALL.into_iter().map(|m| view! {
                    <span class="yc-row" style="gap:5px;font-size:0.78rem;color:var(--yc-ink-secondary)">
                        <span class="yc-mood-swatch" style=format!("--mood-color:{};width:10px;height:10px", m.color_hex())></span>
                        {m.label()}
                    </span>
                }).collect_view()}
            </div>
        </header>

        <Card>
            <label>"Reflection year"<select class="yc-select" disabled=busy prop:value=move ||year.get().to_string() on:change=move |ev|if let Ok(y)=event_target_value(&ev).parse(){year.set(y)}>
            {(2000..=2100).rev().map(|y|view!{<option value=y selected=move ||year.get()==y>{y}</option>}).collect_view()}
            </select></label>
            <p role="status">{move ||if busy.get(){"Updating…".to_owned()}else if error.get(){"Could not load this year. Reload to retry.".into()}else{format!("{} days recorded",mood_map.with(|m|m.len()))}}</p>
            <div class="yc-year-poster-wrap">
                <div class="yc-year-poster">
                    <div class="yc-month-row yc-day-header-row" aria-hidden="true">
                        <span class="yc-month-label"></span>
                        <div class="yc-month-dots">
                            {(1..=31u32).map(|d| view! {
                                <span class="yc-day-num">{d}</span>
                            }).collect_view()}
                        </div>
                    </div>
                    {move || {
                        let all_dots = build_year_dots(year.get(), &mood_map.get());
                        (1..=12u32).map(|m| {
                            let m_dots: Vec<_> = all_dots.iter().filter(|d| d.date.month() == m).cloned().collect();
                            view! {
                                <div class="yc-month-row">
                                    <span class="yc-month-label">{month_names[(m - 1) as usize]}</span>
                                    <div class="yc-month-dots">
                                        {m_dots.into_iter().map(|dot| {
                                            let label = format!("{} — {}", dot.date.format("%d %b %Y"), dot.mood.map(|x| x.label()).unwrap_or("No entry"));
                                            let bg = dot.mood.map(|x| format!("background:{}", x.color_hex())).unwrap_or_default();
                                            let is_sel = selected_dot.get().map(|(sd, _)| sd == dot.date).unwrap_or(false);
                                            let cls = if is_sel { "yc-dot-cell active" } else { "yc-dot-cell" };
                                            view! {
                                                <button
                                                    type="button"
                                                    class=cls
                                                    style=bg
                                                    disabled=move ||busy.get()||error.get()
                                                    aria-pressed=is_sel.to_string()
                                                    title=label.clone()
                                                    aria-label=label
                                                    on:click=move |_| set_selected_dot.set(Some((dot.date, dot.mood)))
                                                ></button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>
            </div>
            <Show when=move || selected_dot.get().is_some()>
                <div class="yc-guest-bar yc-mt-3">
                    <div class="yc-stack" style="gap:8px;flex:1">
                        <span class="yc-num" style="font-weight:600">
                            {move || {
                                if let Some((d, m)) = selected_dot.get() {
                                    format!("{} — {}", d.format("%A, %d %B %Y"), m.map(|x| x.label()).unwrap_or("Unrecorded"))
                                } else {
                                    String::new()
                                }
                            }}
                        </span>
                        <div class="yc-row">
                            {MoodLevel::ALL.into_iter().map(|m| view! {
                                <button
                                    type="button"
                                    class="yc-btn yc-btn-sm" disabled=busy
                                    on:click=move |_| {
                                        if let Some((d, _)) = selected_dot.get() {
                                            busy.set(true);
                                            api::spawn(async move {
                                                let body = UpsertMoodRequest { logged_on: d, mood: m, note: None };
                                                match api::send_json::<_, DailyMood>("PUT", "/api/mood", &body).await {
                                                    Ok(_) => {
                                                        set_mood_map.update(|mp| { mp.insert(d, m); });
                                                        set_selected_dot.set(Some((d, Some(m))));
                                                        auth.show_toast(format!("Mood updated for {}.", d.format("%d %b")));
                                                    }
                                                    Err(e) => auth.show_toast(e),
                                                }
                                                busy.set(false);
                                            });
                                        }
                                    }
                                >
                                    <span class="yc-mood-swatch" style=format!("--mood-color:{};width:9px;height:9px", m.color_hex())></span>
                                    <span>{m.label()}</span>
                                </button>
                            }).collect_view()}
                        </div>
                    </div>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| set_selected_dot.set(None)>"Close"</button>
                </div>
            </Show>
        </Card>
    }
}
