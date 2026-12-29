use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_db as db;
use yearcraft_shared::intelligence::{generate_recommendations, IntelligenceInput, Recommendation};

pub async fn worker(pool: PgPool) {
    loop {
        let delay = match refresh(&pool, None).await {
            Ok(true) => 1,
            Ok(false) => 60,
            Err(_) => {
                tracing::warn!("Intelligence refresh failed, retry scheduled");
                30
            }
        };
        tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
    }
}

// Lease without holding a connection during analysis. Any source write cancels publication.
async fn refresh(pool: &PgPool, owner: Option<Uuid>) -> Result<bool, Error> {
    let job = sqlx::query_as::<_, (Uuid, Uuid)>(
        "UPDATE intelligence_jobs SET lease=gen_random_uuid(),
        retry_at=now()+interval '2 minutes' WHERE user_id=(
        SELECT user_id FROM intelligence_jobs WHERE ($1::uuid IS NULL OR user_id=$1)
        AND greatest(due_at,retry_at)<=now() ORDER BY greatest(due_at,retry_at)
        LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING user_id,lease",
    )
    .bind(owner)
    .fetch_optional(pool)
    .await?;
    let Some((id, lease)) = job else {
        return Ok(false);
    };
    let (today, next) = sqlx::query_as::<_, (NaiveDate, DateTime<Utc>)>(
        "SELECT (now() AT TIME ZONE zone)::date,
        ((now() AT TIME ZONE zone)::date+1)::timestamp AT TIME ZONE zone
        FROM (SELECT coalesce(e.timezone,p.timezone,'UTC') AS zone FROM user_preferences p
        LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1) t",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    let recs = analyse(pool, id, today).await?;
    sqlx::query(
        "UPDATE intelligence_jobs SET recommendations=$3, due_at=$4, retry_at=now(),lease=NULL
        WHERE user_id=$1 AND lease=$2",
    )
    .bind(id)
    .bind(lease)
    .bind(sqlx::types::Json(recs))
    .bind(next)
    .execute(pool)
    .await?;
    Ok(true)
}

async fn analyse(
    pool: &PgPool,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<Vec<Recommendation>, Error> {
    let prefs = db::get_intelligence_prefs(pool, user_id).await?;
    if !prefs.enabled {
        return Ok(vec![]);
    }
    let tasks = if prefs.scheduling_enabled {
        db::list_tasks(pool, user_id, None).await?
    } else {
        vec![]
    };
    let habits = if prefs.habits_enabled {
        db::list_habits(pool, user_id, today).await?
    } else {
        vec![]
    };
    let goals = if prefs.goals_enabled {
        db::list_goals(pool, user_id).await?
    } else {
        vec![]
    };
    let (sleep_sample_count, avg_sleep_hours) = if prefs.wellness_enabled {
        db::get_recent_sleep_stats(pool, user_id, today - Duration::days(13)).await?
    } else {
        (0, None)
    };
    let mut currency = String::new();
    let mut savings_target = None;
    let mut net_balance = Decimal::ZERO;
    let mut monthly_income = Decimal::ZERO;
    let mut monthly_expenses = Decimal::ZERO;
    if prefs.finance_enabled {
        currency = db::get_user_locale_prefs(pool, user_id).await?.0;
        if let Some(goal) = db::list_savings_goals(pool, user_id)
            .await?
            .into_iter()
            .find(|g| g.current_amount < g.target_amount)
        {
            let flows=sqlx::query_as::<_,(Decimal,Decimal)>("SELECT
                coalesce(sum(amount) FILTER(WHERE is_income),0),
                coalesce(sum(amount) FILTER(WHERE NOT is_income),0)
                FROM transactions WHERE user_id=$1 AND occurred_on >= date_trunc('month',$2::date::timestamp)-interval '1 month'
                AND occurred_on < date_trunc('month',$2::date::timestamp) HAVING count(*) FILTER(WHERE is_income)>0 AND count(*) FILTER(WHERE NOT is_income)>0")
                .bind(user_id).bind(today).fetch_optional(pool).await?;
            if let Some((income, expenses)) = flows {
                monthly_income = income;
                monthly_expenses = expenses;
                net_balance = goal.current_amount;
                savings_target = Some((goal.title, goal.target_amount));
            }
        }
    }
    Ok(generate_recommendations(&IntelligenceInput {
        today,
        currency: &currency,
        prefs: &prefs,
        tasks: &tasks,
        habits: &habits,
        goals: &goals,
        net_balance,
        savings_target,
        monthly_income,
        monthly_expenses,
        sleep_sample_count,
        avg_sleep_hours,
    }))
}

pub async fn visible(pool: &PgPool, id: Uuid) -> Result<Vec<Recommendation>, Error> {
    refresh(pool, Some(id)).await?;
    let rows = sqlx::query_scalar::<_, sqlx::types::Json<Vec<Recommendation>>>(
        "SELECT recommendations FROM intelligence_jobs
        WHERE user_id=$1 AND due_at>now() AND recommendations IS NOT NULL",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    let hidden = db::list_hidden_rec_keys(pool, id).await?;
    Ok(rows
        .0
        .into_iter()
        .filter(|r| !hidden.contains(&r.key))
        .collect())
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL DATABASE_URL"]
async fn queue_recovery() {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    db::run_migrations(&pool).await.unwrap();
    let mut ids = vec![];
    for _ in 0..2 {
        let email = format!("{}@example.test", Uuid::new_v4());
        ids.push(
            db::create_user_with_preferences(&pool, &email, "unused", "Test")
                .await
                .unwrap()
                .id,
        );
    }
    let id = ids[0];
    sqlx::query("INSERT INTO tasks(user_id,title,due_date) VALUES($1,'Review',current_date-3)")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE intelligence_jobs SET lease=gen_random_uuid(), retry_at=now()+interval '1 minute' WHERE user_id=$1").bind(id).execute(&pool).await.unwrap();
    assert!(!refresh(&pool, Some(id)).await.unwrap());
    sqlx::query("UPDATE intelligence_jobs SET retry_at=now() WHERE user_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (a, b) = tokio::join!(refresh(&pool, Some(id)), refresh(&pool, Some(id)));
    assert_ne!(a.unwrap(), b.unwrap());
    assert_eq!(visible(&pool, id).await.unwrap().len(), 1);
    assert!(visible(&pool, ids[1]).await.unwrap().is_empty());
    sqlx::query("INSERT INTO intelligence_prefs(user_id,enabled) VALUES($1,false) ON CONFLICT(user_id) DO UPDATE SET enabled=false").bind(id).execute(&pool).await.unwrap();
    assert!(visible(&pool, id).await.unwrap().is_empty());
    for owner in ids {
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(owner)
            .execute(&pool)
            .await
            .unwrap();
        assert!(!refresh(&pool, Some(owner)).await.unwrap());
    }
}
