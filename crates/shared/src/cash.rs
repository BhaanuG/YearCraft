use chrono::{Months, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub balance: Decimal,
    pub reserve: Decimal,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub due: NaiveDate,
    pub monthly: bool,
    pub kind: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub id: Uuid,
    pub category: String,
    pub limit_amount: Decimal,
    pub spent: Decimal,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Debt {
    pub id: Uuid,
    pub name: String,
    pub outstanding: Decimal,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Movement {
    pub source: String,
    pub target: String,
    pub amount: Decimal,
    pub date: NaiveDate,
    pub repayment: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashBook {
    pub tracked_net: Decimal,
    pub debts: Vec<Debt>,
    pub recent: Vec<Movement>,
    pub today: NaiveDate,
    pub accounts: Vec<Account>,
    pub rules: Vec<Rule>,
    pub budgets: Vec<Budget>,
    pub goals: Vec<crate::SavingsGoal>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CashChange {
    Debt {
        name: String,
        outstanding: Decimal,
    },
    Move {
        id: Uuid,
        source: Uuid,
        destination: Option<Uuid>,
        debt: Option<Uuid>,
        amount: Decimal,
    },
    Account {
        name: String,
        balance: Decimal,
        reserve: Decimal,
    },
    Rule {
        name: String,
        amount: Decimal,
        due: NaiveDate,
        monthly: bool,
        kind: String,
    },
    Budget {
        category: String,
        limit: Decimal,
    },
    RemoveRule(Uuid),
    Contribution {
        id: Uuid,
        goal: Uuid,
        account: Uuid,
        amount: Decimal,
    },
    Goal {
        id: Uuid,
        title: String,
        target: Decimal,
        due: NaiveDate,
    },
}
pub fn installment(today: NaiveDate, date: NaiveDate, remaining: Decimal) -> (u32, Decimal) {
    use chrono::Datelike;
    let months = (12 * (date.year() - today.year()) + date.month() as i32 - today.month() as i32
        + i32::from(date.succ_opt().is_some_and(|d| d.day() == 1)))
    .max(0) as u32;
    let amount = remaining
        .checked_div(Decimal::from(months))
        .unwrap_or_default()
        .round_dp_with_strategy(2, rust_decimal::RoundingStrategy::ToPositiveInfinity);
    (months, amount)
}

pub struct Forecast {
    pub opening: Option<Decimal>,
    pub end: Decimal,
    pub low: Decimal,
    pub pressure: Option<NaiveDate>,
    pub items: Vec<(NaiveDate, usize)>,
}
impl CashBook {
    pub fn forecast(&self, extra: Decimal) -> Forecast {
        let opening = (!self.accounts.is_empty()).then(|| {
            self.accounts
                .iter()
                .map(|a| a.balance - a.reserve)
                .sum::<Decimal>()
        });
        let mut balance = opening.unwrap_or_default() - extra;
        let mut low = balance;
        let mut pressure = (balance < Decimal::ZERO && opening.is_some()).then_some(self.today);
        let mut items = Vec::new();
        for (idx, r) in self.rules.iter().enumerate() {
            use chrono::Datelike;
            let offset = ((self.today.year() - r.due.year()) * 12 + self.today.month() as i32
                - r.due.month() as i32)
                .max(0) as u32;
            for m in offset..=offset + 3 {
                if !r.monthly && m != 0 {
                    break;
                }
                if let Some(d) = r.due.checked_add_months(Months::new(m)) {
                    if (0..30).contains(&(d - self.today).num_days()) {
                        items.push((d, idx))
                    }
                }
            }
        }
        items.sort_by_key(|(d, i)| (*d, self.rules[*i].kind == "income"));
        for &(date, i) in &items {
            let r = &self.rules[i];
            balance += if r.kind == "income" {
                r.amount
            } else {
                -r.amount
            };
            low = low.min(balance);
            if opening.is_some() && balance < Decimal::ZERO {
                pressure.get_or_insert(date);
            }
        }
        Forecast {
            opening,
            end: balance,
            low,
            pressure,
            items,
        }
    }
}
#[test]
fn leap_installment_boundaries() {
    let day = |month, date| NaiveDate::from_ymd_opt(2028, month, date).unwrap();
    let remaining = Decimal::from(100);
    assert_eq!(
        installment(day(1, 15), day(3, 31), remaining),
        (3, Decimal::new(3334, 2))
    );
    assert_eq!(
        installment(day(1, 15), day(2, 29), remaining),
        (2, Decimal::from(50))
    );
    assert_eq!(
        installment(day(1, 15), day(2, 28), remaining),
        (1, remaining)
    );
    assert_eq!(
        installment(day(2, 29), day(2, 28), remaining),
        (0, Decimal::ZERO)
    );
}
#[test]
fn leap_payment_before_income() {
    let today = NaiveDate::from_ymd_opt(2028, 2, 1).unwrap();
    let rule = Rule {
        id: Uuid::nil(),
        name: "Rent".into(),
        amount: Decimal::new(10001, 2),
        kind: "bill".into(),
        due: today.pred_opt().unwrap(),
        monthly: true,
    };
    let book = CashBook {
        tracked_net: Decimal::from(110),
        debts: vec![],
        recent: vec![],
        today,
        accounts: vec![Account {
            id: Uuid::nil(),
            name: "Cash".into(),
            balance: Decimal::from(110),
            reserve: Decimal::TEN,
        }],
        rules: vec![
            Rule {
                kind: "income".into(),
                ..rule.clone()
            },
            rule,
        ],
        budgets: vec![],
        goals: vec![],
    };
    let f = book.forecast(Decimal::ZERO);
    assert_eq!(f.pressure, NaiveDate::from_ymd_opt(2028, 2, 29));
    assert_eq!(f.low, Decimal::new(-1, 2));
    assert_eq!(f.end, Decimal::from(100));
}

use crate::{
    format_money,
    intelligence::{InsightCategory, InsightUrgency, Recommendation, RecommendationAction},
};
pub fn add_cash_evidence(rows: &mut Vec<Recommendation>, book: &CashBook, currency: &str) {
    let forecast = book.forecast(Decimal::ZERO);
    let debt: Decimal = book.debts.iter().map(|d| d.outstanding).sum();
    let money = |v| format_money(v, currency);
    for r in rows
        .iter_mut()
        .filter(|r| r.key.starts_with("fin:deadline:"))
    {
        if forecast.opening.is_some() {
            r.supporting_data.push_str(&format!(
                " The 30-day low after reserves and scheduled cash flows is {} before new savings.",
                money(forecast.low)
            ));
        } else {
            r.supporting_data
                .push_str(" No account balance was recorded. Available cash is unknown.");
        }
        if debt > Decimal::ZERO {
            r.supporting_data.push_str(&format!(" Outstanding principal is {}. Only separately scheduled payments enter the forecast.",money(debt)));
        }
        r.sources.extend(
            book.accounts
                .iter()
                .map(|a| a.id)
                .chain(book.debts.iter().map(|d| d.id))
                .chain(book.rules.iter().map(|r| r.id)),
        );
    }
    rows.extend(alerts(book, currency, forecast));
}
fn alerts(book: &CashBook, currency: &str, f: Forecast) -> Vec<Recommendation> {
    let mut rows = vec![];
    let money = |v| format_money(v, currency);
    let mut add = |key: String,
                   title: String,
                   observation: String,
                   supporting_data: String,
                   date: NaiveDate,
                   sources: Vec<Uuid>| {
        rows.push(Recommendation{
            key,sources,as_of:Some(book.today),routine_limit:None,category:InsightCategory::Finance,urgency:InsightUrgency::Attention,
            title,observation,supporting_data,
            reason:"Review payment dates and essential costs before making other plans. A reminder can help you check the balance in time.".into(),
            suggested_action_label:"Set review date".into(),action:RecommendationAction::CashReview{date},
            assumptions:"Only recorded entries are included. Expected cash flows are separate from posted transactions. Outflows precede income on the same date.".into(),
            module_href:"/Finances".into()
        })
    };
    for b in &book.budgets {
        if b.spent > b.limit_amount {
            add(
                format!("budget:{}", b.id),
                format!("Review the {} budget", b.category),
                format!(
                    "Spending is {} above this month's limit.",
                    money(b.spent - b.limit_amount)
                ),
                format!(
                    "{} recorded against {}.",
                    money(b.spent),
                    money(b.limit_amount)
                ),
                book.today,
                vec![b.id],
            );
        }
    }
    let required: Decimal = book
        .goals
        .iter()
        .filter(|g| g.current_amount < g.target_amount)
        .filter_map(|g| {
            Some(
                installment(
                    book.today,
                    g.target_date?,
                    g.target_amount - g.current_amount,
                )
                .1,
            )
        })
        .sum();
    if f.opening.is_some() && required > Decimal::ZERO && required > f.low {
        add("cash:reserve".into(),"Check savings before setting money aside".into(),
        format!("Reserving the next {} month-end total today would leave a low of {} over 30 days.",money(required),money(f.low-required)),
        format!("Lowest projected balance after reserves is {}. Compare a smaller amount in Finances or review deadlines. Later deposits may have different timing.",money(f.low)),
        book.today,book.goals.iter().map(|g|g.id).chain(book.accounts.iter().map(|a|a.id)).chain(book.rules.iter().map(|r|r.id)).collect());
    }
    if let Some(date) = f.pressure {
        add(
            format!("cash:{}", date),
            "Check upcoming cash pressure".into(),
            format!("Your planned balance after reserves falls below zero on {date}."),
            format!("Lowest projected balance over 30 days: {}.", money(f.low)),
            date,
            book.accounts
                .iter()
                .map(|a| a.id)
                .chain(book.rules.iter().map(|r| r.id))
                .collect(),
        );
    }
    for &(date, i) in &f.items {
        let rule = &book.rules[i];
        if rule.kind != "income" && (date - book.today).num_days() <= 7 {
            add(
                format!("payment:{}:{date}", rule.id),
                format!("{} is coming up", rule.name),
                format!("{} expected on {date}.", money(rule.amount)),
                format!(
                    "Recorded {} · {}",
                    rule.kind,
                    if rule.monthly { "monthly" } else { "one time" }
                ),
                date,
                vec![rule.id],
            );
        }
    }
    rows
}
