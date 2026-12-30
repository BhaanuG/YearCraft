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
    let job = sqlx::query_as::<_, (Uuid, Uuid, Vec<String>)>(
        "UPDATE intelligence_jobs SET lease=gen_random_uuid(),
        retry_at=now()+interval '45 seconds' WHERE user_id=(
        SELECT user_id FROM intelligence_jobs WHERE ($1::uuid IS NULL OR user_id=$1)
        AND greatest(due_at,retry_at)<=now() ORDER BY greatest(due_at,retry_at)
        LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING user_id,lease,CASE WHEN daily_at<=now() THEN ARRAY['all'] ELSE dirty END",
    )
    .bind(owner)
    .fetch_optional(pool)
    .await?;
    let Some((id, lease, areas)) = job else {
        return Ok(false);
    };
    let started = std::time::Instant::now();
    let result=tokio::time::timeout(std::time::Duration::from_secs(120), async {
        let work=process(pool,id,lease,&areas);
        tokio::pin!(work);
        loop {
            tokio::select! {
                result=&mut work => return result,
                _=tokio::time::sleep(std::time::Duration::from_secs(15))=>{
                    let renewed=sqlx::query("UPDATE intelligence_jobs SET retry_at=now()+interval '45 seconds'
                        WHERE user_id=$1 AND lease=$2 AND retry_at>clock_timestamp()")
                        .bind(id).bind(lease).execute(pool).await?;
                    if renewed.rows_affected()==0 {return Ok(false)}
                }
            }
        }
    }).await.unwrap_or(Err(Error::PoolTimedOut));
    if result.is_err() {
        sqlx::query(
            "UPDATE intelligence_jobs SET lease=NULL,failures=least(failures+1,10),
            retry_at=now()+interval '15 seconds'*power(2,least(failures,6))
            WHERE user_id=$1 AND lease=$2",
        )
        .bind(id)
        .bind(lease)
        .execute(pool)
        .await?;
    }
    tracing::info!(
        elapsed_ms = started.elapsed().as_millis() as u64,
        published = matches!(result, Ok(true)),
        failed = result.is_err(),
        "Insight refresh"
    );
    result
}

async fn process(pool: &PgPool, id: Uuid, lease: Uuid, areas: &[String]) -> Result<bool, Error> {
    let (today, next) = sqlx::query_as::<_, (NaiveDate, DateTime<Utc>)>(
        "SELECT (now() AT TIME ZONE zone)::date,
        ((now() AT TIME ZONE zone)::date+1)::timestamp AT TIME ZONE zone
        FROM (SELECT coalesce(e.timezone,p.timezone,'UTC') AS zone FROM user_preferences p
        LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1) t",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    let recs = analyse(pool, id, today, areas).await?;
    sqlx::query_scalar("SELECT publish_insights($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(lease)
        .bind(areas)
        .bind(sqlx::types::Json(recs))
        .bind(next)
        .fetch_one(pool)
        .await
}

async fn analyse(
    pool: &PgPool,
    user_id: Uuid,
    today: NaiveDate,
    areas: &[String],
) -> Result<Vec<Recommendation>, Error> {
    let mut prefs = db::get_intelligence_prefs(pool, user_id).await?;
    if !prefs.enabled {
        return Ok(vec![]);
    }
    let changed = |name: &str| areas.iter().any(|a| a == "all" || a == name);
    prefs.scheduling_enabled &= changed("scheduling");
    prefs.habits_enabled &= changed("habit");
    prefs.goals_enabled &= changed("goal");
    prefs.wellness_enabled &= changed("wellness");
    prefs.finance_enabled &= changed("finance");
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
    let mut savings = vec![];
    let mut previous_surplus = None;
    if prefs.finance_enabled {
        currency = db::get_user_locale_prefs(pool, user_id).await?.0;
        savings = db::list_savings_goals(pool, user_id).await?;
        if savings
            .iter()
            .any(|g| g.target_date.is_some() && g.current_amount < g.target_amount)
        {
            previous_surplus=sqlx::query_scalar::<_,Decimal>("SELECT sum(CASE WHEN is_income THEN amount ELSE -amount END)
                FROM transactions WHERE user_id=$1 AND occurred_on >= date_trunc('month',$2::date::timestamp)-interval '1 month'
                AND occurred_on < date_trunc('month',$2::date::timestamp) HAVING bool_or(is_income) AND bool_or(NOT is_income)")
                .bind(user_id).bind(today).fetch_optional(pool).await?;
        }
    }
    Ok(generate_recommendations(&IntelligenceInput {
        today,
        currency: &currency,
        prefs: &prefs,
        tasks: &tasks,
        habits: &habits,
        goals: &goals,
        savings: &savings,
        previous_surplus,
        sleep_sample_count,
        avg_sleep_hours,
    }))
}

pub async fn visible(pool: &PgPool, id: Uuid) -> Result<Vec<Recommendation>, Error> {
    refresh(pool, Some(id)).await?;
    let rows=sqlx::query_scalar::<_,sqlx::types::Json<Recommendation>>(
        "SELECT payload || jsonb_build_object('key',id) FROM insights
        WHERE user_id=$1 AND current_version AND valid_until>now()
        AND (status IN ('new','active','viewed') OR (status='snoozed' AND snooze_until<=now()))
        AND EXISTS(SELECT FROM intelligence_jobs j WHERE j.user_id=$1 AND j.daily_at>now()
            AND NOT ('all'=ANY(j.dirty) OR category=ANY(j.dirty)))
        ORDER BY CASE payload->>'urgency' WHEN 'action_needed' THEN 1 WHEN 'attention' THEN 2 ELSE 3 END,version DESC")
        .bind(id).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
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
    sqlx::query("INSERT INTO focus_sessions(user_id,mode,actual_minutes,started_at,ended_at)
        SELECT $1,kind,25,date_trunc('week',now())-interval '2 days',date_trunc('week',now())-interval '2 days'+interval '25 minutes'
        FROM unnest(ARRAY['break','pomodoro']) kind").bind(id).execute(&pool).await.unwrap();
    sqlx::query("UPDATE intelligence_jobs SET lease=gen_random_uuid(), retry_at=now()+interval '1 minute' WHERE user_id=$1").bind(id).execute(&pool).await.unwrap();
    assert!(!refresh(&pool, Some(id)).await.unwrap());
    sqlx::query("UPDATE intelligence_jobs SET retry_at=now() WHERE user_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (a, b) = tokio::join!(refresh(&pool, Some(id)), refresh(&pool, Some(id)));
    assert_ne!(a.unwrap(), b.unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT focus_minutes FROM period_reviews WHERE user_id=$1 AND period='week'"
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap(),
        25
    );
    let hours=sqlx::query_scalar::<_,i32>("SELECT extract(epoch FROM (((d+1)::timestamp AT TIME ZONE 'America/New_York')-(d::timestamp AT TIME ZONE 'America/New_York')))::int/3600 FROM unnest(ARRAY[date '2026-03-08',date '2026-11-01']) d ORDER BY d").fetch_all(&pool).await.unwrap();
    assert_eq!(hours, [23, 25]);
    assert_eq!(visible(&pool, id).await.unwrap().len(), 1);
    assert!(visible(&pool, ids[1]).await.unwrap().is_empty());
    let overdue = Uuid::parse_str(&visible(&pool, id).await.unwrap()[0].key).unwrap();
    use crate::decision::apply;
    assert!(apply(&pool, ids[1], overdue, "dismissed", None)
        .await
        .is_err());
    apply(&pool, id, overdue, "dismissed", None).await.unwrap();
    sqlx::query("INSERT INTO goals(user_id,title,target_date) VALUES($1,'Study',current_date+4)")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let current = visible(&pool, id).await.unwrap();
    assert_eq!(current.len(), 1);
    let goal = Uuid::parse_str(&current[0].key).unwrap();
    assert!(apply(&pool, id, goal, "accepted", Some(" ")).await.is_err());
    let (a, b) = tokio::join!(
        apply(&pool, id, goal, "accepted", None),
        apply(&pool, id, goal, "accepted", None)
    );
    a.unwrap();
    b.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tasks WHERE user_id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    sqlx::query("UPDATE goals SET progress=100 WHERE user_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(apply(&pool, id, goal, "accepted", None).await.is_err());
    sqlx::query("INSERT INTO intelligence_prefs(user_id,enabled) VALUES($1,false) ON CONFLICT(user_id) DO UPDATE SET enabled=false").bind(id).execute(&pool).await.unwrap();
    assert!(visible(&pool, id).await.unwrap().is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM insights WHERE user_id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM period_reviews WHERE user_id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    let amount = Decimal::new(40125, 2);
    let day = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
    let first = db::upsert_primary_savings_goal(
        &pool,
        id,
        "Study",
        Decimal::from(900),
        Some(amount),
        Some(day),
        false,
    )
    .await
    .unwrap();
    assert_eq!(first.current_amount, amount);
    assert_eq!(first.target_date, Some(day));
    let revised =
        db::upsert_primary_savings_goal(&pool, id, "Study", Decimal::from(950), None, None, true)
            .await
            .unwrap();
    assert_eq!(first.id, revised.id);
    assert_eq!(revised.target_date, None);
    assert_eq!(revised.current_amount, amount);
    assert!(db::list_savings_goals(&pool, ids[1])
        .await
        .unwrap()
        .is_empty());
    for owner in ids {
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(owner)
            .execute(&pool)
            .await
            .unwrap();
        assert!(!refresh(&pool, Some(owner)).await.unwrap());
    }
}
