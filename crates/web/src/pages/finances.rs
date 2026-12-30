//! Finances page — executive ledger, multi-currency selector, and illustrated savings jar.

use super::{today_naive, UpsertSavingsBody};
use crate::{api, components::Card, AuthState};
use leptos::prelude::*;
use rust_decimal::Decimal;
use yearcraft_shared::{
    calc::savings_fill_percent,
    format_money,
    intelligence::{simulate_savings, SavingsSimulationInput},
    CreateTransactionRequest, FinancialTransaction, SavingsGoal, CURRENCIES,
};
#[component]
fn SavingsJarIllustration(percent: Signal<Decimal>) -> impl IntoView {
    let liquid_h = move || {
        let p = percent
            .get()
            .to_string()
            .parse::<f32>()
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);
        p * 1.12
    };
    let liquid_y = move || 168.0 - liquid_h();

    view! {
        <svg viewBox="0 0 140 190" width="128" height="174" role="img" aria-label="Savings progress jar">
            <defs>
                <clipPath id="ycJarClip">
                    <path d="M30,66 Q30,52 44,50 L96,50 Q110,52 110,66 L112,158 Q112,172 96,172 L44,172 Q28,172 28,158 Z"/>
                </clipPath>
                <linearGradient id="ycJarWater" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#5b9277"/>
                    <stop offset="100%" stop-color="#2d5a43"/>
                </linearGradient>
            </defs>
            // Lid
            <rect x="40" y="18" width="60" height="14" rx="4" fill="#c9c2b2" stroke="#8f8776" stroke-width="1.5"/>
            <rect x="44" y="32" width="52" height="10" rx="2" fill="#e5e0d4" stroke="#8f8776" stroke-width="1.5"/>
            // Jar outer body
            <path
                d="M30,66 Q30,52 44,50 L96,50 Q110,52 110,66 L112,158 Q112,172 96,172 L44,172 Q28,172 28,158 Z"
                fill="#f4f2ed"
                stroke="#8f8776"
                stroke-width="2"
            />
            // Liquid fill clipped to jar interior
            <g clip-path="url(#ycJarClip)">
                <rect x="24" y=liquid_y width="92" height=liquid_h fill="url(#ycJarWater)" fill-opacity="0.86"/>
                <ellipse cx="70" cy=liquid_y rx="44" ry="4.5" fill="#7cb197" fill-opacity="0.72"/>
            </g>
            // Measurement tick marks
            <line x1="36" y1="140" x2="46" y2="140" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            <line x1="36" y1="112" x2="48" y2="112" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            <line x1="36" y1="84" x2="46" y2="84" stroke="#8f8776" stroke-width="1.2" stroke-opacity="0.7"/>
            // Subtle glass reflection
            <path d="M98,66 L99,154" fill="none" stroke="#ffffff" stroke-width="3" stroke-linecap="round" stroke-opacity="0.65"/>
        </svg>
    }
}

/// Circular progress ring for Apple Health-inspired wellness metrics.

#[component]
pub fn FinancesPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let today = today_naive();
    let (txs, set_txs) = signal(Vec::<FinancialTransaction>::new());
    let (category, set_category) = signal(String::new());
    let (amount_str, set_amount_str) = signal(String::new());
    let (is_income, set_is_income) = signal(true);
    let saved = RwSignal::new("0".to_string());
    let deadline = RwSignal::new(String::new());
    let name = RwSignal::new("Savings".to_string());
    let ready = RwSignal::new(false);
    let recorded = move || {
        Decimal::from_str_exact(saved.get().trim())
            .ok()
            .filter(|d| {
                *d >= Decimal::ZERO
                    && *d < Decimal::from(1_000_000_000_000i64)
                    && d.round_dp(2) == *d
            })
    };
    let (target_str, set_target_str) = signal("50000.00".to_string());
    let (sim_monthly, set_sim_monthly) = signal("10000".to_string());
    let (sim_months, set_sim_months) = signal("4".to_string());
    let (currency, set_currency) = signal("INR".to_string());

    Effect::new(move |_| {
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                if let Ok(list) =
                    api::get_json::<Vec<FinancialTransaction>>("/api/finances/transactions").await
                {
                    set_txs.set(list);
                }
                if let Ok(sgs) =
                    api::get_json::<Vec<SavingsGoal>>("/api/finances/savings-goals").await
                {
                    ready.set(true);
                    if let Some(first) = sgs.into_iter().next() {
                        name.set(first.title);
                        saved.set(first.current_amount.to_string());
                        deadline.set(first.target_date.map(|d| d.to_string()).unwrap_or_default());
                        set_target_str.set(first.target_amount.round_dp(2).to_string());
                    }
                }
                if let Ok(loc) = api::get_json::<serde_json::Value>("/api/preferences/locale").await
                {
                    if let Some(code) = loc.get("currency").and_then(|v| v.as_str()) {
                        set_currency.set(code.to_string());
                    }
                }
            });
        }
    });

    let totals = move || {
        let mut inc = Decimal::ZERO;
        let mut exp = Decimal::ZERO;
        for tx in txs.get() {
            if tx.is_income {
                inc += tx.amount;
            } else {
                exp += tx.amount;
            }
        }
        (inc, exp, inc - exp)
    };

    let fill_pct = Signal::derive(move || {
        let target = Decimal::from_str_exact(target_str.get().trim()).unwrap_or(Decimal::ZERO);
        if target < Decimal::new(1, 2) {
            return Decimal::ZERO;
        }
        savings_fill_percent(recorded().unwrap_or_default(), target)
    });

    let add_tx = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if auth.user_id.get().is_none() {
            auth.auth_modal_open.set(true);
            return;
        }
        let Ok(amt) = Decimal::from_str_exact(amount_str.get().trim()) else {
            auth.show_toast("Please enter a valid amount.");
            return;
        };
        if amt <= Decimal::ZERO {
            auth.show_toast("Amount must be greater than zero.");
            return;
        }
        let cat = category.get().trim().to_string();
        if cat.is_empty() {
            return;
        }
        let inc = is_income.get();
        api::spawn(async move {
            let body = CreateTransactionRequest {
                amount: amt.round_dp(2),
                category: cat,
                is_income: inc,
                description: None,
                occurred_on: today,
            };
            match api::send_json::<_, FinancialTransaction>(
                "POST",
                "/api/finances/transactions",
                &body,
            )
            .await
            {
                Ok(tx) => {
                    set_txs.update(|l| l.insert(0, tx));
                    set_category.set(String::new());
                    set_amount_str.set(String::new());
                }
                Err(e) => auth.show_toast(e),
            }
        });
    };

    view! {
        <header class="yc-page-head">
            <div>
                <div class="yc-eyebrow">"Money"</div>
                <h1>"Finances"</h1>
            </div>
            <div class="yc-row">
                <a href="/api/finances/export.csv" class="yc-btn yc-btn-sm" download="yearcraft-finances.csv">"Export CSV"</a>
                <select
                    class="yc-select"
                    aria-label="Display currency"
                    prop:value=currency
                    on:change=move |ev| {
                        let code = event_target_value(&ev);
                        set_currency.set(code.clone());
                        if auth.user_id.get().is_some() {
                            api::spawn(async move {
                                #[derive(serde::Serialize)]
                                struct LocaleBody {
                                    currency: String,
                                    planning_year: i16,
                                }
                                let _ = api::send_json::<_, serde_json::Value>(
                                    "PUT",
                                    "/api/preferences/locale",
                                    &LocaleBody { currency: code, planning_year: 2027 },
                                )
                                .await;
                            });
                        }
                    }
                >
                    {CURRENCIES.into_iter().map(|(code, _sym, label, _dp)| view! { <option value=code>{label}</option> }).collect_view()}
                </select>
            </div>
        </header>

        <div class="yc-kpi-grid">
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Income"</div>
                <div class="yc-kpi-value yc-amount-in">{move || format_money(totals().0, &currency.get())}</div>
            </Card>
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Expenses"</div>
                <div class="yc-kpi-value yc-amount-out">{move || format_money(totals().1, &currency.get())}</div>
            </Card>
            <Card class="yc-card-tight">
                <div class="yc-eyebrow">"Balance"</div>
                <div class="yc-kpi-value">{move || format_money(totals().2, &currency.get())}</div>
            </Card>
        </div>

        <div class="yc-fin-layout">
            <Card>
                <h2>"Transactions"</h2>
                <form class="yc-inline-form yc-mt-2" on:submit=add_tx>
                    <input type="text" class="yc-input" placeholder="Category (e.g. Salary, Groceries)" prop:value=category on:input=move |ev| set_category.set(event_target_value(&ev))/>
                    <input type="text" class="yc-input" style="max-width:135px" placeholder="Amount" prop:value=amount_str on:input=move |ev| set_amount_str.set(event_target_value(&ev))/>
                    <select class="yc-select" on:change=move |ev| set_is_income.set(event_target_value(&ev) == "income")>
                        <option value="income">"Income"</option>
                        <option value="expense">"Expense"</option>
                    </select>
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>
                <div class="yc-mt-2">
                    <Show
                        when=move || !txs.get().is_empty()
                        fallback=|| view! { <div class="yc-empty">"No transactions recorded yet."</div> }
                    >
                        <ul class="yc-list">
                            <For each=move || txs.get() key=|tx| tx.id let:tx>
                                <li class="yc-task-row">
                                    <div>
                                        <div style="font-weight:500">{tx.category.clone()}</div>
                                        <div class="yc-subtle yc-num">{tx.occurred_on.format("%d %b %Y").to_string()}</div>
                                    </div>
                                    <div class="yc-row">
                                        <span class=if tx.is_income { "yc-amount-in" } else { "yc-amount-out" }>
                                            {move || {
                                                let f = format_money(tx.amount, &currency.get());
                                                if tx.is_income { format!("+{f}") } else { format!("−{f}") }
                                            }}
                                        </span>
                                        <button type="button" class="yc-icon-btn" on:click=move |_| {
                                            let tid = tx.id;
                                            api::spawn(async move {
                                                if api::send_empty("DELETE", &format!("/api/finances/transactions/{tid}")).await.is_ok() {
                                                    set_txs.update(|l| l.retain(|x| x.id != tid));
                                                }
                                            });
                                        }>"×"</button>
                                    </div>
                                </li>
                            </For>
                        </ul>
                    </Show>
                </div>
            </Card>

            <Card>
                <div class="yc-row-between">
                    <h2>"Savings Jar"</h2>
                    <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}%", fill_pct.get())}</span>
                </div>
                <div style="display:flex;justify-content:center;padding:16px 0 10px">
                    <SavingsJarIllustration percent=fill_pct/>
                </div>
                <form
                    class="yc-inline-form"
                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        if auth.user_id.get().is_none() {
                            auth.auth_modal_open.set(true);
                            return;
                        }
                        let Ok(target) = Decimal::from_str_exact(target_str.get().trim()) else {
                            auth.show_toast("Please enter a valid savings target.");
                            return;
                        };
                        let Some(current_amount)=recorded() else{auth.show_toast("Check the saved amount.");return};
                        let target_date=deadline.get_untracked().parse().ok();
                        let body=UpsertSavingsBody{title:Some(name.get_untracked()),target_amount:target,current_amount,target_date,clear_deadline:deadline.get_untracked().is_empty()};
                        api::spawn(async move {
                            match api::send_json::<_, SavingsGoal>("PUT", "/api/finances/savings-goals", &body).await {
                                Ok(_) => auth.show_toast("Savings target updated."),
                                Err(e) => auth.show_toast(e),
                            }
                        });
                    }
                >
                    <label>"Goal"<input required maxlength="160" class="yc-input" prop:value=name on:input=move |ev|name.set(event_target_value(&ev))/></label>
                    <label>"Already saved"<input type="number" required min="0" step="0.01" class="yc-input" prop:value=saved on:input=move |ev|saved.set(event_target_value(&ev))/></label>
                    <label>"Deadline (optional)"<input type="date" class="yc-input" prop:value=deadline on:input=move |ev|deadline.set(event_target_value(&ev))/></label>
                    <label>"Target amount"<input type="number" min="0.01" step="0.01" required aria-label="Target amount" class="yc-input" placeholder="Target amount" prop:value=target_str on:input=move |ev| set_target_str.set(event_target_value(&ev))/></label>
                    <button type="submit" disabled=move || !ready.get() class="yc-btn yc-btn-sm yc-btn-primary">"Save goal"</button>
                </form>
            </Card>
        </div>

        <Card>
            <div class="yc-card-head">
                <div>
                    <div class="yc-eyebrow">"What-If Scenario"</div>
                    <h2>"Savings Feasibility Simulator"</h2>
                </div>
                <span class="yc-badge">"Read-only simulation"</span>
            </div>
            <p class="yc-subtle">
                "Explore whether your current contribution pace meets your savings target using exact decimal arithmetic. Changes here never modify your saved records."
            </p>
            <div class="yc-row yc-mt-2">
                <div>
                    <label class="yc-eyebrow">"Monthly contribution"</label>
                    <input type="text" class="yc-input yc-num" style="display:block;width:160px;margin-top:4px" prop:value=sim_monthly on:input=move |ev| set_sim_monthly.set(event_target_value(&ev))/>
                </div>
                <div>
                    <label class="yc-eyebrow">"Months remaining"</label>
                    <input type="number" min="1" max="120" class="yc-input yc-num" style="display:block;width:120px;margin-top:4px" prop:value=sim_months on:input=move |ev| set_sim_months.set(event_target_value(&ev))/>
                </div>
            </div>
            {move || {
                let target = Decimal::from_str_exact(target_str.get().trim()).unwrap_or(Decimal::ZERO);
                let Ok(monthly)=Decimal::from_str_exact(sim_monthly.get().trim()) else{return view!{<p>"Enter a monthly contribution."</p>}.into_any()};
                let Some(months)=sim_months.get().trim().parse::<u32>().ok().filter(|n|(1..=120).contains(n)) else{return view!{<p>"Choose 1 to 120 months."</p>}.into_any()};
                let Some(current_saved)=recorded() else{return view!{<p>"Enter a valid saved amount."</p>}.into_any()};
                if monthly<Decimal::ZERO || monthly>=Decimal::from(1_000_000_000_000i64)||target.round_dp(2)!=target||target<=Decimal::ZERO||target>=Decimal::from(1_000_000_000_000i64)||monthly.round_dp(2)!=monthly {
                    return view!{<p>"Check the target and monthly contribution."</p>}.into_any()
                }
                let res = simulate_savings(&SavingsSimulationInput {
                    target_amount: target,
                    current_saved,
                    monthly_contribution: monthly,
                    months_remaining: months,
                });
                let cur = currency.get();
                view! {
                    <div class="yc-kpi-grid yc-mt-2">
                        <div class="yc-home-step">
                            <div class="yc-eyebrow">"Projected total"</div>
                            <div class="yc-kpi-value" style="font-size:1.25rem">{format_money(res.projected_total, &cur)}</div>
                            <div class="yc-subtle yc-num">{format!("Target: {}", format_money(target, &cur))}</div>
                        </div>
                        <div class="yc-home-step">
                            <div class="yc-eyebrow">{if res.is_on_track { "Projected surplus" } else { "Projected shortfall" }}</div>
                            <div class=if res.is_on_track { "yc-kpi-value yc-amount-in" } else { "yc-kpi-value yc-amount-out" } style="font-size:1.25rem">
                                {format_money(if res.is_on_track { res.surplus } else { res.shortfall }, &cur)}
                            </div>
                            <div class="yc-subtle yc-num">{format!("Required/mo: {}", format_money(res.required_monthly_contribution, &cur))}</div>
                        </div>
                        <div class="yc-home-step">
                            <div class="yc-eyebrow">"At current pace"</div>
                            <div class="yc-kpi-value" style="font-size:1.25rem">
                                {res.projected_months_at_current_rate.map(|m| format!("{m} mo")).unwrap_or_else(|| "—".into())}
                            </div>
                            <div class="yc-subtle yc-num">{format!("Remaining: {}", format_money(res.remaining_needed, &cur))}</div>
                        </div>
                    </div>
                }.into_any()
            }}
        </Card>
    }
}
