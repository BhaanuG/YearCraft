use leptos::prelude::*;
use leptos_router::components::A;

/// Reusable frosted-glass container card.
#[component]
pub fn GlassCard(#[prop(optional, into)] class: String, children: Children) -> impl IntoView {
    view! {
        <section class=format!("yc-glass {}", class)>
            {children()}
        </section>
    }
}

/// Primary navigation sidebar (sticky on desktop, bottom bar on mobile).
#[component]
pub fn Sidebar(#[prop(default = "BLOOM".to_string())] year_word: String) -> impl IntoView {
    let nav_items = [
        ("/", "Today"),
        ("/calendar", "Calendar"),
        ("/health", "Health"),
        ("/goals", "Goals"),
        ("/finances", "Finances"),
        ("/content", "Content"),
        ("/vision-board", "Vision Board"),
        ("/year-in-dots", "Year in Dots"),
        ("/monthly-reset", "Monthly Reset"),
        ("/settings", "Settings"),
    ];

    view! {
        <aside class="yc-glass yc-sidebar" aria-label="Primary Navigation">
            <div class="yc-brand">
                <div class="yc-brand-year">"2027"</div>
                <div class="yc-brand-word">{format!("Year Craft · {year_word}")}</div>
            </div>
            {nav_items
                .into_iter()
                .map(|(href, label)| {
                    view! {
                        <A href=href attr:class="yc-nav-link">
                            <span>{label}</span>
                        </A>
                    }
                })
                .collect_view()}
        </aside>
    }
}
