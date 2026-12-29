//! Year in Dots page — annual reflection poster grouped by month with day-number header.

use crate::{api, components::Card, AuthState};
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use std::collections::BTreeMap;
use yearcraft_shared::{calc::build_year_dots, DailyMood, MoodLevel};

#[component]
pub fn YearInDotsPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let year = 2027;
    let (mood_map, set_mood_map) = signal(BTreeMap::<NaiveDate, MoodLevel>::new());
    let (selected_dot, set_selected_dot) = signal(Option::<(NaiveDate, Option<MoodLevel>)>::None);

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<DailyMood>>(&format!("/api/mood?year={year}")).await
                {
                    set_mood_map.set(list.into_iter().map(|m| (m.logged_on, m.mood)).collect());
                }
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
                <h1>"Year in Dots · 2027"</h1>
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
                        let all_dots = build_year_dots(year, &mood_map.get());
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
                    <span class="yc-num">
                        {move || {
                            if let Some((d, m)) = selected_dot.get() {
                                format!("{} — {}", d.format("%A, %d %B %Y"), m.map(|x| x.label()).unwrap_or("Unrecorded"))
                            } else {
                                String::new()
                            }
                        }}
                    </span>
                    <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| set_selected_dot.set(None)>"Clear"</button>
                </div>
            </Show>
        </Card>
    }
}
