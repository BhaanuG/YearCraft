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
    let (currency, set_currency) = signal(String::new());
    let plan_year = RwSignal::new(None::<i16>);
    let saving_locale = RwSignal::new(false);
    let term = RwSignal::new(String::new());
    let month = RwSignal::new(String::new());
    let direction = RwSignal::new("All".to_string());
    let filtered = move || {
        let q = term.get().to_lowercase();
        let m = month.get();
        let kind = direction.get();
        txs.get()
            .into_iter()
            .filter(|t| {
                (m.is_empty() || t.occurred_on.to_string().starts_with(&m))
                    && (kind == "All" || t.is_income == (kind == "Income"))
                    && (q.is_empty()
                        || t.category.to_lowercase().contains(&q)
                        || t.description
                            .as_ref()
                            .is_some_and(|s| s.to_lowercase().contains(&q)))
            })
            .collect::<Vec<_>>()
    };

    let reload = RwSignal::new(0u32);
    Effect::new(move |_| {
        reload.track();
        if auth.user_id.get().is_some() {
            api::spawn(async move {
                #[derive(serde::Deserialize)]
                struct Locale {
                    currency: String,
                    planning_year: i16,
                }
                let Ok(loc) = api::get_json::<Locale>("/api/preferences/locale").await else {
                    auth.show_toast("Currency unavailable. Reload before recording money.");
                    return;
                };
                set_currency.set(loc.currency);
                plan_year.set(Some(loc.planning_year));
                if let Ok(list) =
                    api::get_json::<Vec<FinancialTransaction>>("/api/finances/transactions").await
                {
                    set_txs.set(list);
                } else {
                    auth.show_toast("Ledger unavailable. Reload before relying on totals.");
                    return;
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
            });
        }
    });

    let totals = move || {
        let mut inc = Decimal::ZERO;
        let mut exp = Decimal::ZERO;
        for tx in filtered() {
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
        if plan_year.get().is_none() || saving_locale.get() {
            auth.show_toast("Wait for currency settings.");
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
                    reload.update(|n| *n += 1);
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
            <Show when=api::local_mode fallback=||view!{<a href="/api/finances/export.csv" class="yc-btn yc-btn-sm" download="yearcraft-finances.csv">"Export CSV"</a>}>
                <button type="button" class="yc-btn yc-btn-sm" on:click=move |_|{
                    #[cfg(feature="hydrate")]
                    api::spawn(async move {
                        match api::get_json::<String>("/api/finances/export.csv").await{
                            Ok(csv)=>crate::vault_store::download_ledger(&csv),
                            Err(e)=>auth.show_toast(e)
                        }
                    })
                }>"Export CSV"</button>
            </Show>
            <select
                class="yc-select"
                aria-label="Display currency" disabled=move ||plan_year.get().is_none()||saving_locale.get()
                prop:value=currency
                on:change=move |ev| {
                    let code = event_target_value(&ev);
                    let Some(planning_year)=plan_year.get_untracked() else{return};
                    set_currency.set(currency.get_untracked());
                    saving_locale.set(true);
                    if auth.user_id.get().is_some() {
                        api::spawn(async move {
                            #[derive(serde::Serialize)]
                            struct LocaleBody {
                                currency: String,
                                planning_year: i16,
                            }
                            let result = api::send_json::<_, serde_json::Value>(
                                "PUT",
                                "/api/preferences/locale",
                                &LocaleBody { currency: code.clone(), planning_year },
                            )
                            .await;
                            match result{Ok(_)=>set_currency.set(code),Err(e)=>auth.show_toast(e)}
                            saving_locale.set(false);
                        });
                    }
                }
            >
                {CURRENCIES.into_iter().map(|(code, _sym, label, _dp)| view! { <option value=code>{label}</option> }).collect_view()}
            </select>
        </div>
    </header>

    <p class="yc-subtle">"One ledger currency. Set it before adding financial records. No exchange-rate conversion."</p>
    <super::ledger::LedgerImport reload/>
    <details><summary>"Filter ledger and totals"</summary>
    <div class="yc-inline-form">
    <input class="yc-input" type="search" aria-label="Find transactions" placeholder="Category or description" bind:value=term/>
    <input class="yc-input" type="month" aria-label="Transaction month" bind:value=month/>
    <select class="yc-select" aria-label="Transaction type" prop:value=direction on:change=move |ev|direction.set(event_target_value(&ev))><option>"All"</option><option>"Income"</option><option>"Expense"</option></select>
    <button class="yc-btn" on:click=move |_|{term.set(String::new());month.set(String::new());direction.set("All".into())}>"Reset filters"</button>
    </div></details>
    <p role="status">{move ||format!("Totals for {} of {} transactions",filtered().len(),txs.with(Vec::len))}</p>
    <details><summary>"Expenses by category"</summary>{move ||{
      let mut groups=std::collections::BTreeMap::new();
      for t in filtered().into_iter().filter(|t|!t.is_income){*groups.entry(t.category).or_insert(Decimal::ZERO)+=t.amount;}
      groups.into_iter().map(|(name,n)|view!{<p>{name}" · "{format_money(n,&currency.get())}</p>}).collect_view()
    }}</details>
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
        <div class="yc-stack" style="gap:18px;min-width:0">
            <Card>
                <h2>"Transactions"</h2>
                <form class="yc-fin-tx-form yc-mt-2" on:submit=add_tx>
                    <label class="yc-field">
                        <span>"Category"</span>
                        <input type="text" class="yc-input" placeholder="e.g. Salary, Groceries" prop:value=category on:input=move |ev| set_category.set(event_target_value(&ev))/>
                    </label>
                    <label class="yc-field">
                        <span>"Amount"</span>
                        <input type="text" class="yc-input yc-num" placeholder="0.00" prop:value=amount_str on:input=move |ev| set_amount_str.set(event_target_value(&ev))/>
                    </label>
                    <label class="yc-field">
                        <span>"Type"</span>
                        <select class="yc-select" prop:value=move || if is_income.get() { "income" } else { "expense" } on:change=move |ev| set_is_income.set(event_target_value(&ev) == "income")>
                            <option value="income">"Income"</option>
                            <option value="expense">"Expense"</option>
                        </select>
                    </label>
                    <button type="submit" class="yc-btn yc-btn-primary">"Add"</button>
                </form>

                <div class="yc-fin-chips yc-mt-2" aria-label="Quick category presets">
                    {[
                        ("Salary", true),
                        ("Freelance", true),
                        ("Groceries", false),
                        ("Rent", false),
                        ("Transport", false),
                        ("Dining", false),
                        ("Utilities", false),
                        ("Health", false),
                    ].into_iter().map(|(label, inc)| view! {
                        <button
                            type="button"
                            class="yc-fin-chip"
                            on:click=move |_| {
                                set_category.set(label.to_string());
                                set_is_income.set(inc);
                            }
                        >{label}</button>
                    }).collect_view()}
                </div>

                <div class="yc-mt-2">
                    <Show
                        when=move || !txs.get().is_empty()
                        fallback=|| view! { <div class="yc-empty">"No transactions recorded yet."</div> }
                    >
                        <ul class="yc-list">
                            <For each=filtered key=|tx| tx.id let:tx>
                                <li class="yc-task-row">
                                    <div>
                                        <div style="font-weight:500">{tx.category.clone()}</div><small>{tx.description.clone()}</small>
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
                                                    reload.update(|n|*n+=1);set_txs.update(|l| l.retain(|x| x.id != tid));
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
                <div class="yc-card-head">
                    <div>
                        <div class="yc-eyebrow">"Breakdown"</div>
                        <h2>"Spending by Category"</h2>
                    </div>
                    <span class="yc-badge yc-badge-accent yc-num">{move || {
                        let (inc, exp, _) = totals();
                        let rate = if inc > Decimal::ZERO {
                            (((inc - exp) * Decimal::from(100)) / inc).round_dp(1)
                        } else {
                            Decimal::ZERO
                        };
                        format!("Savings rate: {rate}%")
                    }}</span>
                </div>
                {move || {
                    let cur = currency.get();
                    let mut by_cat = std::collections::BTreeMap::<String, Decimal>::new();
                    let mut exp_total = Decimal::ZERO;
                    for tx in txs.get() {
                        if !tx.is_income {
                            *by_cat.entry(tx.category).or_insert(Decimal::ZERO) += tx.amount;
                            exp_total += tx.amount;
                        }
                    }
                    if by_cat.is_empty() {
                        return view! {
                            <div class="yc-insights-status yc-mt-2">
                                "Log an expense above to see your category breakdown and savings share."
                            </div>
                        }.into_any();
                    }
                    let mut rows: Vec<(String, Decimal)> = by_cat.into_iter().collect();
                    rows.sort_by_key(|a| std::cmp::Reverse(a.1));
                    let hundred = Decimal::from(100);
                    view! {
                        <div class="yc-stack yc-mt-2" style="gap:10px">
                            {rows.into_iter().take(6).map(|(cat, amt)| {
                                let pct = if exp_total > Decimal::ZERO {
                                    ((amt * hundred) / exp_total).round_dp(0)
                                } else {
                                    Decimal::ZERO
                                };
                                let width_css = format!("width:{pct}%");
                                view! {
                                    <div class="yc-fin-cat-row">
                                        <div class="yc-row-between" style="font-size:0.86rem">
                                            <span style="font-weight:500">{cat}</span>
                                            <span class="yc-subtle yc-num">{format!("{} · {}%", format_money(amt, &cur), pct)}</span>
                                        </div>
                                        <div class="yc-fin-bar-track">
                                            <span class="yc-fin-bar-fill" style=width_css></span>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </Card>

            <Card>
                <div class="yc-card-head">
                    <div>
                        <div class="yc-eyebrow">"Guide · 50 / 30 / 20"</div>
                        <h2>"Suggested Income Split"</h2>
                    </div>
                    <span class="yc-badge">"Read-only"</span>
                </div>
                <p class="yc-subtle">
                    "Reference split calculated from your recorded income using exact decimal math."
                </p>
                {move || {
                    let (inc, _, _) = totals();
                    let cur = currency.get();
                    let needs = (inc * Decimal::new(50, 2)).round_dp(2);
                    let wants = (inc * Decimal::new(30, 2)).round_dp(2);
                    let save = (inc * Decimal::new(20, 2)).round_dp(2);
                    view! {
                        <div class="yc-kpi-grid yc-mt-2">
                            <div class="yc-home-step">
                                <div class="yc-eyebrow">"Needs · 50%"</div>
                                <div class="yc-kpi-value" style="font-size:1.15rem">{format_money(needs, &cur)}</div>
                                <div class="yc-subtle">"Rent, food, bills"</div>
                            </div>
                            <div class="yc-home-step">
                                <div class="yc-eyebrow">"Wants · 30%"</div>
                                <div class="yc-kpi-value" style="font-size:1.15rem">{format_money(wants, &cur)}</div>
                                <div class="yc-subtle">"Dining, travel, fun"</div>
                            </div>
                            <div class="yc-home-step">
                                <div class="yc-eyebrow">"Savings · 20%"</div>
                                <div class="yc-kpi-value yc-amount-in" style="font-size:1.15rem">{format_money(save, &cur)}</div>
                                <div class="yc-subtle">"Goals & buffer"</div>
                            </div>
                        </div>
                    }
                }}
            </Card>
        </div>

        <Card>
            <div class="yc-row-between">
                <h2>"Savings Jar"</h2>
                <span class="yc-badge yc-badge-accent yc-num">{move || format!("{}%", fill_pct.get())}</span>
            </div>
            <div style="display:flex;justify-content:center;padding:16px 0 10px">
                <SavingsJarIllustration percent=fill_pct/>
            </div>
            <form
                class="yc-fin-goal-form"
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
                            Ok(_) => {reload.update(|n|*n+=1);auth.show_toast("Savings target updated.");},
                            Err(e) => auth.show_toast(e),
                        }
                    });
                }
            >
                <label class="yc-field">
                    <span>"Goal"</span>
                    <input required maxlength="160" class="yc-input" prop:value=name on:input=move |ev|name.set(event_target_value(&ev))/>
                </label>
                <label class="yc-field">
                    <span>"Already saved"</span>
                    <input type="number" required min="0" step="0.01" class="yc-input yc-num" prop:value=saved on:input=move |ev|saved.set(event_target_value(&ev))/>
                </label>
                <label class="yc-field">
                    <span>"Deadline (optional)"</span>
                    <input type="date" class="yc-input" prop:value=deadline on:input=move |ev|deadline.set(event_target_value(&ev))/>
                </label>
                <label class="yc-field">
                    <span>"Target amount"</span>
                    <input type="number" min="0.01" step="0.01" required aria-label="Target amount" class="yc-input yc-num" placeholder="Target amount" prop:value=target_str on:input=move |ev| set_target_str.set(event_target_value(&ev))/>
                </label>
                <button type="submit" disabled=move || !ready.get() class="yc-btn yc-btn-primary yc-btn-full">"Save goal"</button>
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
        <div class="yc-fin-sim-inputs yc-mt-2">
            <label class="yc-field">
                <span>"Monthly contribution"</span>
                <input type="text" class="yc-input yc-num" prop:value=sim_monthly on:input=move |ev| set_sim_monthly.set(event_target_value(&ev))/>
            </label>
            <label class="yc-field">
                <span>"Months remaining"</span>
                <input type="number" min="1" max="120" class="yc-input yc-num" prop:value=sim_months on:input=move |ev| set_sim_months.set(event_target_value(&ev))/>
            </label>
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
                <p role="status">{if res.is_on_track {
                    "The planned deposits cover the target under these assumptions.".to_owned()
                } else {
                    let extra=format_money(res.required_monthly_contribution-monthly,&cur);
                    let alternative=res.projected_months_at_current_rate.map(|n|format!(" Alternatively, keep this pace for {n} months in total.")).unwrap_or_default();
                    format!("If essential costs and other goals are covered, compare an additional {extra} per month.{alternative}")
                }}</p>
                <p class="yc-subtle">"Illustration only. Assumes equal deposits, no withdrawals, fees or returns. Check available cash before changing your plan."</p>
            }.into_any()
        }}
    </Card><CashPlanner currency reload/>}
}
#[component]
fn CashPlanner(currency: ReadSignal<String>, reload: RwSignal<u32>) -> impl IntoView {
    use yearcraft_shared::{cash::*, intelligence::IntelligencePreferences};
    let book = RwSignal::new(None::<CashBook>);
    let allowed = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let mode = RwSignal::new("account".to_string());
    let name = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let reserve = RwSignal::new("0".to_string());
    let due = RwSignal::new(String::new());
    let account = RwSignal::new(String::new());
    let goal = RwSignal::new(String::new());
    let monthly = RwSignal::new(false);
    let extra = RwSignal::new("0".to_string());
    let token = RwSignal::new(None);
    Effect::new(move |_| {
        let generation = reload.get();
        api::spawn(async move {
            let prefs =
                api::get_json::<IntelligencePreferences>("/api/intelligence/preferences").await;
            let result = api::get_json::<CashBook>("/api/cash").await;
            if reload.try_get_untracked() != Some(generation) {
                return;
            }
            allowed.set(prefs.is_ok_and(|p| p.enabled && p.finance_enabled));
            match result {
                Ok(b) => book.set(Some(b)),
                Err(_) => {
                    book.set(None);
                    status.set("Could not load the cash plan.".into())
                }
            }
        });
    });
    let save = move |change: CashChange| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        api::spawn(async move {
            match api::send_json::<_, serde_json::Value>("PUT", "/api/cash", &change).await {
                Ok(_) => {
                    token.set(None);
                    amount.set(String::new());
                    status.set("Cash plan saved.".into());
                    reload.update(|n| *n += 1)
                }
                Err(e) => status.set(e.to_string()),
            }
            busy.set(false);
        });
    };
    let change = move || -> Option<CashChange> {
        let amount = Decimal::from_str_exact(amount.get_untracked().trim()).ok()?;
        let name = name.get_untracked();
        let date = || due.get_untracked().parse().ok();
        let id = || {
            let id = token.get_untracked().unwrap_or_else(uuid::Uuid::new_v4);
            token.set(Some(id));
            id
        };
        Some(match mode.get_untracked().as_str() {
            "account" => CashChange::Account {
                name,
                balance: amount,
                reserve: reserve.get_untracked().parse().ok()?,
            },
            "budget" => CashChange::Budget {
                category: name,
                limit: amount,
            },
            "goal" => CashChange::Goal {
                id: id(),
                title: name,
                target: amount,
                due: date()?,
            },
            "debt" => CashChange::Debt {
                name,
                outstanding: amount,
            },
            kind @ ("transfer" | "repayment") => {
                let to = goal.get_untracked().parse().ok()?;
                CashChange::Move {
                    id: id(),
                    source: account.get_untracked().parse().ok()?,
                    destination: (kind == "transfer").then_some(to),
                    debt: (kind == "repayment").then_some(to),
                    amount,
                }
            }
            "contribution" => CashChange::Contribution {
                id: id(),
                account: account.get_untracked().parse().ok()?,
                goal: goal.get_untracked().parse().ok()?,
                amount,
            },
            kind => CashChange::Rule {
                name,
                amount,
                due: date()?,
                kind: kind.into(),
                monthly: monthly.get_untracked(),
            },
        })
    };
    view! {
            <Card class="yc-mt-2">
                <details class="yc-cash-details">
                    <summary class="yc-cash-summary">"Cash plan & upcoming payments"</summary>
                    <p class="yc-subtle yc-mt-1" style="line-height:1.55">
                        "Record only completed movements. No money is sent. Enter outstanding principal as a positive debt balance. Matching debt names replace that balance. Record interest separately as an expense. Net balance includes accounts and savings minus debts. The latest 20 movements appear below. Use one currency. Account balances are snapshots excluding savings. Matching names replace an account, payment of the same type, or current month's category budget."
                    </p>

                    <div class="yc-cash-grid yc-mt-2">
                        <label class="yc-field">
                            <span>"Entry type"</span>
                            <select aria-label="Entry type" class="yc-select" bind:value=mode on:change=move |_|{goal.set(String::new());account.set(String::new());amount.set(String::new());name.set(String::new())}>
                                <option value="account">"Account balance"</option>
                                <option value="income">"Expected income"</option>
                                <option value="bill">"Bill"</option>
                                <option value="expense">"Expected expense"</option>
                                <option value="subscription">"Subscription"</option>
                                <option value="budget">"Budget"</option>
                                <option value="goal">"New savings goal"</option>
                                <option value="transfer">"Record transfer"</option>
    <option value="debt">"Debt balance"</option>
    <option value="repayment">"Record principal repayment"</option>
    <option value="contribution">"Savings contribution"</option>
                            </select>
                        </label>

                        {move || if matches!(mode.get().as_str(),"contribution"|"transfer"|"repayment") {
                            view! {
                                <label class="yc-field">
                                    <span>"From account"</span>
                                    <select aria-label="From account" class="yc-select" bind:value=account>
                                        <option value="">"Choose account"</option>
                                        {book.get().into_iter().flat_map(|b| b.accounts).map(|a| view! {
                                            <option value=a.id.to_string()>{a.name}</option>
                                        }).collect_view()}
                                    </select>
                                </label>
                                <label class="yc-field">
                                    <span>{move ||match mode.get().as_str(){"transfer"=>"To account","repayment"=>"Debt to repay",_=>"To savings goal"}}</span>
    <select class="yc-select" aria-label="Destination" bind:value=goal>
    <option value="">"Choose destination"</option>
    {book.get().into_iter().flat_map(|b|match mode.get().as_str(){
    "transfer"=>b.accounts.into_iter().map(|a|(a.id,a.name)).collect::<Vec<_>>(),
    "repayment"=>b.debts.into_iter().filter(|d|d.outstanding>Decimal::ZERO).map(|d|(d.id,d.name)).collect(),
    _=>b.goals.into_iter().map(|a|(a.id,a.title)).collect()
    }).map(|(id,label)|view!{<option value=id.to_string()>{label}</option>}).collect_view()}
                                    </select>
                                </label>
                            }.into_any()
                        } else {
                            view! {
                                <label class="yc-field">
                                    <span>"Name or budget category"</span>
                                    <input class="yc-input" maxlength="80" placeholder="e.g. Checking, Rent" bind:value=name/>
                                </label>
                            }.into_any()
                        }}

                        <label class="yc-field">
                            <span>"Plan amount"</span>
                            <input class="yc-input yc-num" inputmode="decimal" placeholder="0.00" bind:value=amount/>
                        </label>

                        <Show when=move || mode.get() == "account">
                            <label class="yc-field">
                                <span>"Keep in reserve"</span>
                                <input class="yc-input yc-num" inputmode="decimal" placeholder="0.00" bind:value=reserve/>
                            </label>
                        </Show>

                        <Show when=move || matches!(mode.get().as_str(), "income" | "expense" | "subscription" | "bill" | "goal")>
                            <label class="yc-field">
                                <span>"First payment or target date"</span>
                                <input class="yc-input" type="date" bind:value=due/>
                            </label>
                        </Show>
                    </div>

                    <div class="yc-row-between yc-mt-2" style="flex-wrap:wrap;gap:10px">
                        <div class="yc-row" style="flex-wrap:wrap;gap:12px">
                            <Show when=move || matches!(mode.get().as_str(), "income" | "expense" | "subscription" | "bill")>
                                <label class="yc-subtle">
                                    <input type="checkbox" bind:checked=monthly/>
                                    "Repeat monthly"
                                </label>
                            </Show>
                            <button
                                type="button"
                                class="yc-btn yc-btn-primary yc-btn-sm"
                                disabled=move || busy.get()
                                on:click=move |_| match change() {
                                    Some(c) => save(c),
                                    None => status.set("Check amount, date and selections.".into()),
                                }
                            >"Confirm cash entry"</button>
                        </div>
                        <Show when=move || !status.get().is_empty()>
                            <span class="yc-subtle" role="status">{status}</span>
                        </Show>
                    </div>

                    {move || book.get().map(|b| {
                        let cur = currency.get();
                        let money = |v| format_money(v, &cur);
                        let has_rows = !b.debts.is_empty() || !b.accounts.is_empty() || !b.goals.is_empty() || !b.budgets.is_empty() || !b.rules.is_empty();
                        if !has_rows {
                            return view! { <div class="yc-empty yc-mt-2">"No cash plan entries added yet."</div> }.into_any();
                        }
                        view! {
                            <ul class="yc-list yc-mt-2">
                                <li>{format!("Tracked net balance · {}",money(b.tracked_net))}</li>
    <li class="yc-subtle">"Accounts less debts, plus savings transferred from tracked accounts up to each goal balance. Manual goal progress is excluded. Keep transferred savings separate from account balances."</li>
    {b.debts.iter().map(|d|view!{<li>{format!("{} · {} owed",d.name,money(d.outstanding))}</li>}).collect_view()}
    {b.accounts.iter().map(|a| view! {
                                    <li class="yc-task-row">
                                        <span style="font-weight:500">{a.name.clone()}</span>
                                        <span class="yc-subtle yc-num">{format!("{} · reserve {}", money(a.balance), money(a.reserve))}</span>
                                    </li>
                                }).collect_view()}
                                {b.recent.iter().map(|m|view!{<li>{format!("{} · {} · {} → {} · {}",m.date,if m.repayment{"Repayment"}else{"Transfer"},m.source,m.target,money(m.amount))}</li>}).collect_view()}
    {b.goals.iter().map(|a| view! {
                                    <li class="yc-task-row">
                                        <span style="font-weight:500">{a.title.clone()}</span>
                                        <span class="yc-subtle yc-num">{format!("{} of {}", money(a.current_amount), money(a.target_amount))}</span>
                                    </li>
                                }).collect_view()}
                                {b.budgets.iter().map(|a| view! {
                                    <li class="yc-task-row">
                                        <span style="font-weight:500">{a.category.clone()}</span>
                                        <span class="yc-subtle yc-num">{format!("{} of {} this month", money(a.spent), money(a.limit_amount))}</span>
                                    </li>
                                }).collect_view()}
                                {b.rules.iter().map(|r| {
                                    let id = r.id;
                                    view! {
                                        <li class="yc-task-row">
                                            <div>
                                                <div style="font-weight:500">{r.name.clone()}</div>
                                                <div class="yc-subtle yc-num">{format!("{} · from {} · {}", r.kind, r.due, if r.monthly { "monthly" } else { "once" })}</div>
                                            </div>
                                            <div class="yc-row">
                                                <span class="yc-num" style="font-weight:500">{money(r.amount)}</span>
                                                <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" on:click=move |_| save(CashChange::RemoveRule(id))>"Remove"</button>
                                            </div>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    })}

                    <Show when=move || allowed.get()>
                        <div class="yc-cash-forecast yc-mt-3">
                            <h3>"Next 30 days"</h3>
                            <p class="yc-subtle yc-mt-1">
                                "After reserves, assuming all listed payments are outstanding. Costs precede same-day income."
                            </p>
                            <label class="yc-field yc-mt-2" style="max-width:260px">
                                <span>"What if I set aside today? (preview only)"</span>
                                <input class="yc-input yc-num" bind:value=extra inputmode="decimal"/>
                            </label>
                            <p class="yc-subtle yc-num yc-mt-2" style="line-height:1.6">
                                {move || book.get().map(|b| {
                                    let Ok(v) = Decimal::from_str_exact(extra.get().trim()) else { return "Enter an amount.".into(); };
                                    if v < Decimal::ZERO || v > Decimal::from(1_000_000_000_000i64) { return "Check the scenario amount.".into(); }
                                    let f = b.forecast(Decimal::ZERO);
                                    let alt = b.forecast(v);
                                    let cur = currency.get();
                                    let money = |v| format_money(v, &cur);
                                    let mut report = if f.opening.is_some() {
                                        format!("Lowest balance {} → {}. Closing balance {} → {}.", money(f.low), money(alt.low), money(f.end), money(alt.end))
                                    } else {
                                        "Add an account for a balance forecast.".into()
                                    };
                                    for (d, i) in f.items {
                                        let r = &b.rules[i];
                                        report.push_str(&format!(" · {d} {} {} {}", r.name, r.kind, money(r.amount)));
                                    }
                                    report
                                })}
                            </p>
                        </div>
                    </Show>
                </details>
            </Card>
        }
}
