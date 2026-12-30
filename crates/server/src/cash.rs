use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{
    cash::*,
    format_money,
    intelligence::{InsightCategory, InsightUrgency, Recommendation, RecommendationAction},
    validation::validate_title,
};

pub(crate) async fn day(pool: &PgPool, id: Uuid) -> Result<NaiveDate, Error> {
    sqlx::query_scalar("SELECT (now() AT TIME ZONE coalesce(e.timezone,p.timezone))::date FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1").bind(id).fetch_one(pool).await
}

pub async fn book(pool: &PgPool, id: Uuid) -> Result<CashBook, Error> {
    let today = day(pool, id).await?;
    let accounts = sqlx::query_as::<_, (Uuid, String, Decimal, Decimal)>(
        "SELECT id,name,balance,reserve FROM cash_accounts WHERE user_id=$1 ORDER BY name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, name, balance, reserve)| Account {
        id,
        name,
        balance,
        reserve,
    })
    .collect();
    let rules = sqlx::query_as::<_, (Uuid, String, Decimal, NaiveDate, bool, String)>(
        "SELECT id,name,amount,due,monthly,kind FROM cash_rules WHERE user_id=$1 ORDER BY due,id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, name, amount, due, monthly, kind)| Rule {
        id,
        name,
        amount,
        due,
        monthly,
        kind,
    })
    .collect();
    let budgets=sqlx::query_as::<_,(Uuid,String,Decimal,Decimal)>("SELECT b.id,b.category,b.limit_amount,coalesce(sum(t.amount),0) FROM budgets b
        LEFT JOIN transactions t ON t.user_id=b.user_id AND lower(trim(t.category))=lower(b.category) AND NOT t.is_income
        AND t.occurred_on BETWEEN date_trunc('month',$2::date::timestamp)::date AND $2
        WHERE b.user_id=$1 AND b.month_year=to_char($2::date,'YYYY-MM') GROUP BY b.id ORDER BY b.category").bind(id).bind(today).fetch_all(pool).await?.into_iter().map(|(id,category,limit_amount,spent)|Budget{id,category,limit_amount,spent}).collect();
    Ok(CashBook {
        today,
        accounts,
        rules,
        budgets,
        goals: yearcraft_db::list_savings_goals(pool, id).await?,
    })
}

fn valid(v: Decimal) -> bool {
    v >= Decimal::ZERO && v < Decimal::from(1_000_000_000_000i64) && v.round_dp(2) == v
}
fn name(s: &str) -> Result<String, Error> {
    validate_title(s, 80).map_err(|_| Error::RowNotFound)
}
pub async fn save(pool: &PgPool, user: Uuid, change: CashChange) -> Result<(), Error> {
    let today = day(pool, user).await?;
    match change {
        CashChange::Account {
            name: n,
            balance,
            reserve,
        } if valid(balance.abs()) && valid(reserve) => {
            sqlx::query(
                "INSERT INTO cash_accounts(user_id,name,balance,reserve) VALUES($1,$2,$3,$4)
                ON CONFLICT(user_id,name) DO UPDATE SET balance=$3,reserve=$4",
            )
            .bind(user)
            .bind(name(&n)?)
            .bind(balance)
            .bind(reserve)
            .execute(pool)
            .await?;
        }
        CashChange::Rule {
            name: n,
            amount,
            due,
            monthly,
            kind,
        } if valid(amount)
            && amount > Decimal::ZERO
            && matches!(
                kind.as_str(),
                "expense" | "income" | "bill" | "subscription"
            )
            && (1..=9999).contains(&due.year()) =>
        {
            sqlx::query("INSERT INTO cash_rules(user_id,name,kind,amount,due,monthly) VALUES($1,$2,$3,$4,$5,$6)
                ON CONFLICT(user_id,name,kind) DO UPDATE SET amount=$4,due=$5,monthly=$6").bind(user).bind(name(&n)?).bind(kind).bind(amount).bind(due).bind(monthly).execute(pool).await?;
        }
        CashChange::Budget { category, limit } if valid(limit) => {
            sqlx::query("INSERT INTO budgets(user_id,month_year,category,limit_amount) VALUES($1,$2,$3,$4) ON CONFLICT(user_id,month_year,category) DO UPDATE SET limit_amount=$4")
                .bind(user).bind(today.format("%Y-%m").to_string()).bind(name(&category)?).bind(limit).execute(pool).await?;
        }
        CashChange::RemoveRule(id) => {
            sqlx::query("DELETE FROM cash_rules WHERE user_id=$1 AND id=$2 RETURNING id")
                .bind(user)
                .bind(id)
                .fetch_one(pool)
                .await?;
        }
        CashChange::Goal {
            id,
            title,
            target,
            due,
        } if valid(target) && target > Decimal::ZERO && due >= today && due.year() <= 9999 => {
            sqlx::query("INSERT INTO savings_goals(user_id,id,title,target_amount,target_date) VALUES($1,$2,$3,$4,$5) ON CONFLICT(id) DO NOTHING")
                .bind(user).bind(id).bind(name(&title)?).bind(target).bind(due).execute(pool).await?;
        }
        CashChange::Contribution {
            id,
            goal,
            account,
            amount,
        } if valid(amount) && amount > Decimal::ZERO => {
            let mut tx = pool.begin().await?;
            let inserted=sqlx::query("INSERT INTO savings_entries(user_id,id,goal_id,account_id,amount)
                SELECT $1,$2,$3,$4,$5 FROM savings_goals WHERE user_id=$1 AND id=$3
                AND EXISTS(SELECT FROM cash_accounts WHERE user_id=$1 AND id=$4) ON CONFLICT DO NOTHING")
                .bind(user).bind(id).bind(goal).bind(account).bind(amount).execute(&mut *tx).await?;
            if inserted.rows_affected() == 0 {
                sqlx::query("SELECT id FROM savings_entries WHERE user_id=$1 AND id=$2 AND goal_id=$3 AND account_id=$4 AND amount=$5")
                    .bind(user).bind(id).bind(goal).bind(account).bind(amount).fetch_one(&mut *tx).await?;
            } else {
                sqlx::query("UPDATE cash_accounts SET balance=balance-$3 WHERE user_id=$1 AND id=$2 AND balance-reserve>=$3 RETURNING id")
                    .bind(user).bind(account).bind(amount).fetch_one(&mut *tx).await?;
                sqlx::query("UPDATE savings_goals SET current_amount=current_amount+$3,updated_at=now() WHERE user_id=$1 AND id=$2 AND current_amount+$3<=target_amount RETURNING id")
                    .bind(user).bind(goal).bind(amount).fetch_one(&mut *tx).await?;
            }
            tx.commit().await?;
        }
        _ => return Err(Error::RowNotFound),
    }
    Ok(())
}

pub fn alerts(book: &CashBook, currency: &str) -> Vec<Recommendation> {
    let mut rows = vec![];
    let f = book.forecast(Decimal::ZERO);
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
