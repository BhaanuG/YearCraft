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
