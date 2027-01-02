use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{
    cash::*, format_money, intelligence::Recommendation, validation::validate_title,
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
    let debts = sqlx::query_as::<_, (Uuid, String, Decimal)>(
        "SELECT id,name,outstanding FROM debts WHERE user_id=$1 ORDER BY name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, name, outstanding)| Debt {
        id,
        name,
        outstanding,
    })
    .collect();
    let recent=sqlx::query_as::<_,(String,String,Decimal,NaiveDate,bool)>("SELECT a.name,coalesce(b.name,d.name),m.amount,(m.recorded_at AT TIME ZONE coalesce(e.timezone,p.timezone))::date,m.debt IS NOT NULL
FROM cash_movements m JOIN cash_accounts a ON a.id=m.source AND a.user_id=$1
LEFT JOIN cash_accounts b ON b.id=m.destination AND b.user_id=$1
LEFT JOIN debts d ON d.id=m.debt AND d.user_id=$1
JOIN user_preferences p ON p.user_id=$1 LEFT JOIN user_environment_prefs e ON e.user_id=$1
WHERE m.user_id=$1 ORDER BY m.recorded_at DESC,m.id LIMIT 20")
.bind(id).fetch_all(pool).await?.into_iter().map(|(source,target,amount,date,repayment)|Movement{source,target,amount,date,repayment}).collect();
    // One PostgreSQL snapshot prevents mixing balances across a concurrent transfer.
    let tracked_net = sqlx::query_scalar::<_, Decimal>(
        r#"
        SELECT coalesce((SELECT sum(balance) FROM cash_accounts WHERE user_id=$1),0)
          - coalesce((SELECT sum(outstanding) FROM debts WHERE user_id=$1),0)
          + coalesce((SELECT sum(least(g.current_amount,s.contributed))
              FROM savings_goals g JOIN (
                SELECT goal_id,sum(amount) contributed FROM savings_entries
                WHERE user_id=$1 GROUP BY goal_id
              ) s ON s.goal_id=g.id WHERE g.user_id=$1),0)
    "#,
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    Ok(CashBook {
        tracked_net,
        debts,
        recent,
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
        CashChange::Debt {
            name: label,
            outstanding,
        } if valid(outstanding) => {
            sqlx::query(
                "INSERT INTO debts(user_id,name,outstanding) VALUES($1,$2,$3)
 ON CONFLICT(user_id,name) DO UPDATE SET outstanding=$3",
            )
            .bind(user)
            .bind(name(&label)?)
            .bind(outstanding)
            .execute(pool)
            .await?;
        }
        CashChange::Move {
            id,
            source,
            destination,
            debt,
            amount,
        } if valid(amount)
            && amount > Decimal::ZERO
            && destination.is_some() != debt.is_some()
            && destination != Some(source) =>
        {
            let mut tx = pool.begin().await?;
            // Lock in a consistent order even for simultaneous transfers in opposite directions.
            let locked=sqlx::query_scalar::<_,Uuid>("SELECT id FROM cash_accounts WHERE user_id=$1 AND id IN ($2,$3) ORDER BY id FOR UPDATE")
 .bind(user).bind(source).bind(destination).fetch_all(&mut *tx).await?;
            if locked.len() != 1 + usize::from(destination.is_some()) {
                return Err(Error::RowNotFound);
            }
            let inserted=sqlx::query("INSERT INTO cash_movements(user_id,id,source,destination,debt,amount)
 SELECT $1,$2,$3,$4,$5,$6 WHERE $5::uuid IS NULL OR EXISTS(SELECT FROM debts WHERE user_id=$1 AND id=$5)
 ON CONFLICT(user_id,id) DO NOTHING").bind(user).bind(id).bind(source).bind(destination).bind(debt).bind(amount).execute(&mut *tx).await?;
            if inserted.rows_affected() == 0 {
                sqlx::query("SELECT id FROM cash_movements WHERE user_id=$1 AND id=$2 AND source=$3 AND destination IS NOT DISTINCT FROM $4 AND debt IS NOT DISTINCT FROM $5 AND amount=$6")
 .bind(user).bind(id).bind(source).bind(destination).bind(debt).bind(amount).fetch_one(&mut *tx).await?;
            } else {
                sqlx::query("UPDATE cash_accounts SET balance=balance-$3 WHERE user_id=$1 AND id=$2 AND balance-reserve>=$3 RETURNING id").bind(user).bind(source).bind(amount).fetch_one(&mut *tx).await?;
                if let Some(to) = destination {
                    sqlx::query("UPDATE cash_accounts SET balance=balance+$3 WHERE user_id=$1 AND id=$2 AND balance+$3<1000000000000 RETURNING id").bind(user).bind(to).bind(amount).fetch_one(&mut *tx).await?;
                } else {
                    sqlx::query("UPDATE debts SET outstanding=outstanding-$3 WHERE user_id=$1 AND id=$2 AND outstanding>=$3 RETURNING id").bind(user).bind(debt).bind(amount).fetch_one(&mut *tx).await?;
                }
            }
            tx.commit().await?;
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

pub async fn history_context(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
    currency: &str,
    rows: &mut [Recommendation],
) -> Result<(), Error> {
    if !rows.iter().any(|r| r.key.starts_with("fin:deadline:")) {
        return Ok(());
    }
    let months = sqlx::query_as::<_, (NaiveDate, Decimal, Decimal)>(
        "SELECT date_trunc('month',occurred_on::timestamp)::date,
         sum(amount) FILTER(WHERE is_income),sum(amount) FILTER(WHERE NOT is_income)
         FROM transactions WHERE user_id=$1
         AND occurred_on>=date_trunc('month',$2::date::timestamp)-interval '6 months'
         AND occurred_on<date_trunc('month',$2::date::timestamp)
         GROUP BY 1 HAVING bool_or(is_income) AND bool_or(NOT is_income) ORDER BY 1",
    )
    .bind(id)
    .bind(today)
    .fetch_all(pool)
    .await?;
    let net = months
        .iter()
        .map(|(d, i, e)| (*d, Some(*i - *e)))
        .collect::<Vec<_>>();
    let context = if let Some(outlook) = yearcraft_shared::accuracy::monthly(&net, today) {
        let money = |v| format_money(v, currency);
        let method = if outlook.median_won {
            "three-month median"
        } else {
            "last month"
        };
        let model_version = if outlook.median_won {
            "cash-median3-v1"
        } else {
            "cash-last-baseline-v1"
        };
        let residuals = net
            .windows(4)
            .filter_map(|w| {
                let mut prev = [w[0].1?, w[1].1?, w[2].1?];
                let pred = if outlook.median_won {
                    prev.sort();
                    prev[1]
                } else {
                    w[2].1?
                };
                Some(w[3].1? - pred)
            })
            .collect::<Vec<_>>();
        let band = yearcraft_shared::accuracy::scenario_band(
            outlook.central,
            &residuals,
            yearcraft_shared::accuracy::OutcomeDirection::HigherIsBetter,
        );
        let income = months.iter().map(|m| m.1).min().unwrap_or_default();
        let high = months.iter().map(|m| m.1).max().unwrap_or_default();
        let delta = months[5].2 - months[4].2;
        let ev_quality = match outlook.evidence {
            yearcraft_shared::accuracy::EvidenceQuality::EstablishedPattern => {
                "established_pattern"
            }
            yearcraft_shared::accuracy::EvidenceQuality::LimitedEvidence => "limited_evidence",
            yearcraft_shared::accuracy::EvidenceQuality::InsufficientData => "insufficient_data",
        };
        let (lo_bound, hi_bound, scenario_text) = match band {
            Some(b) => (
                Some(b.conservative),
                Some(b.optimistic),
                format!(
                    "Residual-ordered scenarios: conservative {}, expected {} ({method}), optimistic {}.",
                    money(b.conservative),
                    money(b.expected),
                    money(b.optimistic)
                ),
            ),
            None => (
                None,
                None,
                format!("Expected net flow: {} ({method}).", money(outlook.central)),
            ),
        };
        let assumptions = format!(
            "Six consecutive closed months with income and expenses; {method} chosen only when MAE improved and RMSE did not worsen vs last-month baseline."
        );
        // Persist current month's forecast idempotently (owner-scoped, no duplicate rows).
        if let Some(horizon_date) = chrono::Datelike::with_day(&today, 1) {
            let _ = sqlx::query(
                "INSERT INTO intelligence_predictions
                 (user_id, category, subject_key, model_version, horizon_date, predicted_value, lower_bound, upper_bound, evidence_quality, assumptions)
                 VALUES ($1, 'cash_flow', 'monthly_net', $2, $3, $4, $5, $6, $7, $8)
                 ON CONFLICT (user_id, category, subject_key, horizon_date) DO NOTHING",
            )
            .bind(id)
            .bind(model_version)
            .bind(horizon_date)
            .bind(outlook.central.round_dp(2))
            .bind(lo_bound.map(|v| v.round_dp(2)))
            .bind(hi_bound.map(|v| v.round_dp(2)))
            .bind(ev_quality)
            .bind(&assumptions)
            .execute(pool)
            .await;
        }
        // Evaluate any matured prior closed-month predictions (zero future-data leakage).
        let _ = sqlx::query(
            "WITH actuals AS (
                SELECT date_trunc('month', occurred_on::timestamp)::date AS m,
                       sum(CASE WHEN is_income THEN amount ELSE -amount END) AS net
                FROM transactions
                WHERE user_id = $1
                  AND occurred_on < date_trunc('month', $2::date::timestamp)
                GROUP BY 1
                HAVING bool_or(is_income) AND bool_or(NOT is_income)
             )
             UPDATE intelligence_predictions p
             SET actual_value = a.net,
                 signed_error = p.predicted_value - a.net,
                 evaluated_at = now(),
                 status = 'evaluated'
             FROM actuals a
             WHERE p.user_id = $1
               AND p.category = 'cash_flow'
               AND p.subject_key = 'monthly_net'
               AND p.status = 'pending'
               AND p.horizon_date = a.m",
        )
        .bind(id)
        .bind(today)
        .execute(pool)
        .await;
        format!(
            " {} from six closed months with both income and expenses. Income ranged from {} to {}. Spending changed by {} in the last month. {} Three matched rolling tests: MAE {} vs baseline {}, RMSE {} vs {}, bias {}. Empirical residual bounds are not probability guarantees; do not treat them as spendable cash.",
            outlook.evidence.label(),
            money(income),
            money(high),
            money(delta),
            scenario_text,
            money(outlook.median.mae),
            money(outlook.last.mae),
            money(outlook.median.rmse),
            money(outlook.last.rmse),
            money(if outlook.median_won { outlook.median.bias } else { outlook.last.bias })
        )
    } else {
        " Insufficient data for scenarios. Six consecutive closed months with recorded income and expenses are required."
            .into()
    };
    for r in rows
        .iter_mut()
        .filter(|r| r.key.starts_with("fin:deadline:"))
    {
        r.supporting_data.push_str(&context);
    }
    Ok(())
}
