use crate::{api, components::Card};
use leptos::prelude::*;
use yearcraft_shared::{BalanceLog, BalanceWeek, Book};

fn shelf(b: &Book) -> &'static str {
    if b.page == 0 {
        "To read"
    } else if b.page == b.pages {
        "Finished"
    } else {
        "Reading"
    }
}
#[component]
pub fn LibraryPage() -> impl IntoView {
    let books = RwSignal::new(Vec::<Book>::new());
    let editing = RwSignal::new(None::<Book>);
    let title = RwSignal::new(String::new());
    let author = RwSignal::new(String::new());
    let pages = RwSignal::new(String::new());
    let page = RwSignal::new("0".to_string());
    let filter = RwSignal::new("All");
    let busy = RwSignal::new(true);
    let message = RwSignal::new("Loading shelf…".to_string());
    let edit = move |b: Option<Book>| {
        title.set(b.as_ref().map(|v| v.title.clone()).unwrap_or_default());
        author.set(b.as_ref().map(|v| v.author.clone()).unwrap_or_default());
        pages.set(b.as_ref().map(|v| v.pages.to_string()).unwrap_or_default());
        page.set(b.as_ref().map_or(0, |v| v.page).to_string());
        editing.set(b);
    };
    Effect::new(move |_| {
        api::spawn(async move {
            match api::get_json::<Vec<Book>>("/api/books").await {
                Ok(rows) => {
                    books.set(rows);
                    busy.set(false);
                    message.set(String::new())
                }
                Err(e) => message.set(e),
            }
        })
    });
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        let mut b = editing.get_untracked().unwrap_or_else(|| Book {
            id: uuid::Uuid::new_v4(),
            title: String::new(),
            author: String::new(),
            pages: 0,
            page: 0,
            revision: 0,
        });
        b.title = title.get_untracked();
        b.author = author.get_untracked();
        b.pages = pages.get_untracked().parse().unwrap_or(0);
        b.page = page.get_untracked().parse().unwrap_or(-1);
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, Book>("PUT", "/api/books", &b).await {
                Ok(row) => {
                    books.update(|all| {
                        all.retain(|v| v.id != row.id);
                        all.insert(0, row)
                    });
                    edit(None);
                    filter.set("All");
                    message.set("Book saved.".into())
                }
                Err(e) => message.set(e),
            }
            busy.set(false)
        })
    };
    view! {
    <h1>"Library"</h1>
    <Card>
    <form class="yc-binding" on:submit=save>
    <fieldset disabled=busy>
    <legend>{move ||if editing.get().is_some(){"Update your bookmark"}else{"Add a book"}}</legend>
    <label>"Book title"<input class="yc-input" required maxlength="180" bind:value=title/></label>
    <label>"Author"<input class="yc-input" maxlength="120" bind:value=author/></label>
    <label>"Total pages"<input class="yc-input" type="number" min="1" max="100000" required bind:value=pages/></label>
    <label>"Pages read"<input class="yc-input" type="number" min="0" max=pages required bind:value=page/></label>
    <button class="yc-btn yc-btn-primary" type="submit">{move ||if editing.get().is_some(){"Save progress"}else{"Add to shelf"}}</button>
    {move ||editing.get().map(|_|view!{<button class="yc-btn" type="button" on:click=move |_|edit(None)>"Cancel"</button>})}
    </fieldset></form>
    <p role="status">{message}</p>
    <div class="yc-palettes">{["All","To read","Reading","Finished"].into_iter().map(|name|view!{
    <button aria-pressed=move ||(filter.get()==name).to_string() on:click=move |_|filter.set(name)>{name}</button>}).collect_view()}</div>
    <p>"Select a book to update your place."</p>
    <div class="yc-shelf">{move ||{
    let selected=filter.get();
    let list=books.get().into_iter().filter(|b|selected=="All"||selected==shelf(b)).collect::<Vec<_>>();
    if list.is_empty(){return view!{<p>"No books on this shelf yet."</p>}.into_any()}
    list.into_iter().map(|b|{
    let label=format!("{} · {} / {} · {}%",shelf(&b),b.page,b.pages,b.page*100/b.pages);
    let cover=b.title.clone();let by=b.author.clone();let total=b.pages;let read=b.page;
    view!{<button disabled=busy on:click=move |_|edit(Some(b.clone()))>
    <span class="yc-cover"><strong>{cover}</strong><small>{by}</small><svg viewBox="0 0 120 42" aria-hidden="true"><path fill="none" stroke="currentColor" d="M0 40L32 9L63 40M40 30L70 2L110 40M65 29L85 12L120 40M0 40H120"/></svg></span>
    <progress aria-label="Reading progress" max=total value=read></progress>{label}</button>}
    }).collect_view().into_any()
    }}</div>
    </Card>
    }
}

const AREAS: [&str; 8] = [
    "Health",
    "Rest",
    "Relationships",
    "Home",
    "Money",
    "Work",
    "Learning",
    "Joy",
];
const COLORS: [&str; 8] = [
    "#78ac90", "#8aa8c9", "#cb8e97", "#d6ac76", "#a1af70", "#6b9baf", "#a090bf", "#dd9271",
];
fn petal(i: usize, value: i32) -> String {
    let a = i as f64 * std::f64::consts::FRAC_PI_4;
    let b = a + std::f64::consts::FRAC_PI_4;
    let r = f64::from(value) * 10.;
    format!(
        "M0 0 L{} {} A{r} {r} 0 0 1 {} {} Z",
        r * a.sin(),
        -r * a.cos(),
        r * b.sin(),
        -r * b.cos()
    )
}

#[component]
pub fn BalanceWheel() -> impl IntoView {
    let ratings = RwSignal::new([5; 8]);
    let intention = RwSignal::new(String::new());
    let week = RwSignal::new(None);
    let revision = RwSignal::new(0_i64);
    let history = RwSignal::new(Vec::<BalanceWeek>::new());
    let message = RwSignal::new("Loading…".to_string());
    let busy = RwSignal::new(true);
    Effect::new(move |_| {
        api::spawn(async move {
            match api::get_json::<BalanceLog>("/api/balance").await {
                Ok(log) => {
                    week.set(Some(log.monday));
                    if let Some(current) = log.weeks.iter().find(|w| w.week == log.monday) {
                        ratings.set(current.ratings);
                        intention.set(current.intention.clone());
                        revision.set(current.revision)
                    }
                    history.set(
                        log.weeks
                            .into_iter()
                            .filter(|w| w.week != log.monday)
                            .collect(),
                    );
                    busy.set(false);
                    message.set(String::new())
                }
                Err(e) => message.set(e),
            }
        })
    });
    let save = move |_| {
        let Some(week) = week.get_untracked() else {
            return;
        };
        if busy.get_untracked() {
            return;
        }
        let b = BalanceWeek {
            week,
            ratings: ratings.get_untracked(),
            intention: intention.get_untracked(),
            revision: revision.get_untracked(),
        };
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, BalanceWeek>("PUT", "/api/balance", &b).await {
                Ok(row) => {
                    revision.set(row.revision);
                    message.set("Check-in saved.".into())
                }
                Err(e) => message.set(e),
            }
            busy.set(false)
        })
    };
    view! {
    <Card>
    <details class="yc-balance"><summary>"Life balance wheel"</summary>
    <p>{move ||week.get().map(|d:chrono::NaiveDate|format!("Week of {d}"))}" · How satisfied do you feel in each area, from 0 to 10?"
    {move ||(revision.get()==0).then_some(" Start at 5 and adjust before saving.")}</p>
    <div class="yc-compass">
    <svg viewBox="-106 -106 212 212" role="img" aria-label="Life balance by area, clockwise from Health. Values shown on sliders.">
    {(0..8).map(|i|view!{<path d=move ||petal(i,ratings.get()[i]) fill=COLORS[i] stroke="var(--yc-surface)"/>}).collect_view()}
    {[20,40,60,80,100].into_iter().map(|r|view!{<circle r=r fill="none" stroke="currentColor" opacity="0.23"/>}).collect_view()}
    </svg>
    <div>{AREAS.into_iter().enumerate().map(|(i,name)|view!{
    <label><span style=format!("background:{}",COLORS[i])></span>{name}
    <input type="range" disabled=busy min="0" max="10" prop:value=move ||ratings.get()[i] on:input=move |ev|{if let Ok(n)=event_target_value(&ev).parse(){ratings.update(|v|v[i]=n);message.set(String::new())}}/>
    {move ||ratings.get()[i]}</label>
    }).collect_view()}</div>
    </div>
    <label>"One small change for this week"<input disabled=busy class="yc-input" maxlength="400" bind:value=intention on:input=move |_|message.set(String::new())/></label>
    <button class="yc-btn yc-btn-primary" disabled=busy on:click=save>"Save check-in"</button>
    <p role="status">{message}</p>
    {move ||history.get().into_iter().map(|b|view!{<details><summary>{b.week.to_string()}</summary>
    <p>{AREAS.into_iter().zip(b.ratings).map(|(k,v)|format!("{k} {v}")).collect::<Vec<_>>().join(" · ")}</p><p>{b.intention}</p></details>}).collect_view()}
    <a href="/Insights.rs">"Weekly reflections in Insights"</a>
    </details>
    </Card>
    }
}
