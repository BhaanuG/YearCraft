use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_db as db;
use yearcraft_shared::intelligence::{generate_recommendations, IntelligenceInput, Recommendation};

pub async fn worker(pool: PgPool) {
    loop {
        let delay = match refresh(&pool, None).await {
            // Drain missed work one account at a time, yielding between claims.
            Ok(true) => 100,
            Ok(false) => 60_000,
            Err(_) => {
                tracing::warn!("Intelligence refresh failed, retry scheduled");
                30_000
            }
        };
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
    }
}

// Lease without holding a connection during analysis. Any source write cancels publication.
async fn refresh(pool: &PgPool, owner: Option<Uuid>) -> Result<bool, Error> {
    let job = sqlx::query_as::<_, (Uuid, Uuid, Vec<String>)>(
        "UPDATE intelligence_jobs SET lease=gen_random_uuid(),
        retry_at=now()+interval '45 seconds' WHERE user_id=(
        SELECT user_id FROM intelligence_jobs WHERE ($1::uuid IS NULL OR user_id=$1)
        AND greatest(due_at,retry_at)<=now() ORDER BY greatest(due_at,retry_at)
        LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING user_id,lease,CASE WHEN daily_at<=now() THEN ARRAY['all'] WHEN cardinality(dirty)=0 THEN ARRAY['scheduling'] ELSE dirty END",
    )
    .bind(owner)
    .fetch_optional(pool)
    .await?;
    let Some((id, lease, areas)) = job else {
        return Ok(false);
    };
    run_leased(
        pool,
        id,
        lease,
        process(pool, id, lease, &areas),
        std::time::Duration::from_secs(15),
        std::time::Duration::from_secs(120),
    )
    .await
}

async fn run_leased(
    pool: &PgPool,
    id: Uuid,
    lease: Uuid,
    work: impl std::future::Future<Output = Result<bool, Error>>,
    heartbeat: std::time::Duration,
    limit: std::time::Duration,
) -> Result<bool, Error> {
    let started = std::time::Instant::now();
    let result=tokio::time::timeout(limit, async {
        tokio::pin!(work);
        loop {
            tokio::select! {
                result=&mut work => return result,
                _=tokio::time::sleep(heartbeat)=>{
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
    let _ = maintain_predictions(pool, id, lease, today).await;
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

/// Bounded prediction lifecycle maintenance: prune stale rows (>180d), remove predictions
/// whose source savings goal was deleted, expire missed horizons (never fabricate late outcomes),
/// compute real pace-based savings forecasts (never storing target as forecast), and guard all
/// writes with the active job lease and current consent state.
async fn maintain_predictions(
    pool: &PgPool,
    user_id: Uuid,
    lease: Uuid,
    today: NaiveDate,
) -> Result<(), Error> {
    sqlx::query(
        "DELETE FROM intelligence_predictions
         WHERE user_id = $1 AND issued_at < now() - interval '180 days'",
    )
    .bind(user_id)
    .execute(pool)
    .await?;

    // Remove savings predictions if the source goal was deleted or target_date changed/removed.
    sqlx::query(
        "DELETE FROM intelligence_predictions p
         WHERE p.user_id = $1
           AND p.category = 'savings'
           AND NOT EXISTS (
               SELECT 1 FROM savings_goals g
               WHERE g.user_id = $1 AND g.id::text = p.subject_key AND g.target_date = p.horizon_date
           )",
    )
    .bind(user_id)
    .execute(pool)
    .await?;

    // Mark any pending prediction whose horizon window passed without a timely snapshot as expired.
    // Never fabricate a late outcome from whatever balance exists weeks later.
    sqlx::query(
        "UPDATE intelligence_predictions
         SET status = 'expired'
         WHERE user_id = $1
           AND status = 'pending'
           AND category = 'savings'
           AND $2::date > horizon_date + 3",
    )
    .bind(user_id)
    .bind(today)
    .execute(pool)
    .await?;

    // Also expire generic pending rows more than 31 days past horizon.
    sqlx::query(
        "UPDATE intelligence_predictions
         SET status = 'expired'
         WHERE user_id = $1
           AND status = 'pending'
           AND horizon_date < $2::date - 31",
    )
    .bind(user_id)
    .bind(today)
    .execute(pool)
    .await?;

    // Record pace-based savings forecasts (`savings-pace-v1`) ONLY from real contribution history,
    // guarded against concurrent lease loss or consent withdrawal. Target amount is stored strictly
    // in `assumptions`, NEVER as `predicted_value`.
    sqlx::query(
        "WITH contrib AS (
            SELECT goal_id,
                   count(*)::int AS n,
                   sum(amount) AS total_amt,
                   min(recorded_at)::date AS first_day
            FROM savings_entries
            WHERE user_id = $1
              AND recorded_at >= now() - interval '180 days'
            GROUP BY goal_id
         )
         INSERT INTO intelligence_predictions
         (user_id, category, subject_key, model_version, horizon_date, predicted_value, evidence_quality, assumptions)
         SELECT $1,
                'savings',
                g.id::text,
                'savings-pace-v1',
                g.target_date,
                round(
                    g.current_amount
                    + (c.total_amt / greatest((($2::date - c.first_day)::numeric / 30.0), 1.0))
                      * greatest(((g.target_date - $2::date)::numeric / 30.0), 0.0),
                    2
                ),
                CASE WHEN c.n >= 3 THEN 'limited_evidence' ELSE 'insufficient_data' END,
                format(
                    'Target: %s. Forecast = current balance (%s) + observed monthly contribution pace from %s recorded contribution(s) x remaining months. Assumes unchanged pace and no withdrawals.',
                    g.target_amount, g.current_amount, c.n
                )
         FROM savings_goals g
         JOIN contrib c ON c.goal_id = g.id
         WHERE g.user_id = $1
           AND g.target_date IS NOT NULL
           AND g.target_date > $2::date
           AND g.target_amount > 0
           AND EXISTS (
               SELECT 1 FROM intelligence_jobs j
               WHERE j.user_id = $1 AND j.lease = $3::uuid AND j.retry_at > clock_timestamp()
           )
           AND EXISTS (
               SELECT 1 FROM intelligence_prefs ip
               WHERE ip.user_id = $1 AND ip.enabled AND ip.finance_enabled
           )
         ON CONFLICT (user_id, category, subject_key, horizon_date) DO NOTHING",
    )
    .bind(user_id)
    .bind(today)
    .bind(lease)
    .execute(pool)
    .await?;

    // Evaluate savings forecasts strictly within the original horizon window (0..=+3 days).
    sqlx::query(
        "UPDATE intelligence_predictions p
         SET actual_value = g.current_amount,
             signed_error = p.predicted_value - g.current_amount,
             evaluated_at = now(),
             status = 'evaluated'
         FROM savings_goals g
         WHERE p.user_id = $1
           AND g.user_id = $1
           AND p.category = 'savings'
           AND p.status = 'pending'
           AND p.subject_key = g.id::text
           AND $2::date BETWEEN p.horizon_date AND p.horizon_date + 3
           AND EXISTS (
               SELECT 1 FROM intelligence_jobs j
               WHERE j.user_id = $1 AND j.lease = $3::uuid AND j.retry_at > clock_timestamp()
           )
           AND EXISTS (
               SELECT 1 FROM intelligence_prefs ip
               WHERE ip.user_id = $1 AND ip.enabled AND ip.finance_enabled
           )",
    )
    .bind(user_id)
    .bind(today)
    .bind(lease)
    .execute(pool)
    .await?;

    Ok(())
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
    let consent = prefs.clone();
    let changed = |name: &str| areas.iter().any(|a| a == "all" || a == name);
    prefs.scheduling_enabled &= changed("scheduling");
    prefs.habits_enabled &= changed("habit");
    prefs.goals_enabled &= changed("goal");
    prefs.wellness_enabled &= changed("wellness");
    prefs.finance_enabled &= changed("finance");
    let tasks = if prefs.scheduling_enabled {
        sqlx::query_as::<_,(Uuid,String)>("SELECT id,title FROM tasks WHERE user_id=$1 AND NOT completed AND due_date<$2 ORDER BY due_date,priority DESC,id")
            .bind(user_id).bind(today).fetch_all(pool).await?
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
    let (sleep_ids, avg_sleep_hours) = if prefs.wellness_enabled {
        db::get_recent_sleep_stats(pool, user_id, today - Duration::days(13)).await?
    } else {
        (vec![], None)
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
    let mut rows = generate_recommendations(&IntelligenceInput {
        today,
        currency: &currency,
        prefs: &prefs,
        overdue: &tasks,
        habits: &habits,
        goals: &goals,
        savings: &savings,
        previous_surplus,
        sleep_sample_count: sleep_ids.len(),
        avg_sleep_hours,
    });
    if let Some(sleep) = rows
        .iter_mut()
        .find(|r| r.category == yearcraft_shared::intelligence::InsightCategory::Wellness)
    {
        sleep.sources = sleep_ids;
        let pairs = sqlx::query_as::<_,(Uuid,Uuid,Option<Decimal>,Option<Decimal>,i16,i16,i32,i32)>(
            "SELECT a.id,b.id,a.sleep_hours,b.sleep_hours,a.water_glasses,b.water_glasses,a.steps,b.steps
             FROM health_logs a JOIN health_logs b ON b.user_id=a.user_id AND b.logged_on=a.logged_on+7
             WHERE a.user_id=$1 AND b.logged_on BETWEEN $2::date-6 AND $2")
            .bind(user_id).bind(today).fetch_all(pool).await?;
        let mut comparisons = Vec::new();
        for (name, values) in [
            (
                "sleep hours",
                pairs.iter().map(|p| (p.2, p.3)).collect::<Vec<_>>(),
            ),
            (
                "water glasses",
                pairs
                    .iter()
                    .map(|p| (Some(p.4.into()), Some(p.5.into())))
                    .collect(),
            ),
            (
                "steps",
                pairs
                    .iter()
                    .map(|p| (Some(p.6.into()), Some(p.7.into())))
                    .collect(),
            ),
        ] {
            if let Some(summary) = paired_summary(name, &values) {
                comparisons.push(summary);
            }
        }
        if !comparisons.is_empty() {
            sleep.supporting_data.push_str(&format!(" Matched weekdays, previous week to latest seven days (medians): {}. Zero or absent entries excluded because default zeros can be ambiguous. No causal inference.",comparisons.join(", ")));
            sleep.sources.extend(pairs.iter().flat_map(|p| [p.0, p.1]));
            sleep.sources.sort_unstable();
            sleep.sources.dedup();
        }
    }
    if prefs.finance_enabled {
        crate::cash::history_context(pool, user_id, today, &currency, &mut rows).await?;
        let book = crate::cash::book(pool, user_id).await?;
        let forecast = book.forecast(Decimal::ZERO);
        let debt: Decimal = book.debts.iter().map(|d| d.outstanding).sum();
        let money = |v| yearcraft_shared::format_money(v, &currency);
        for r in rows
            .iter_mut()
            .filter(|r| r.key.starts_with("fin:deadline:"))
        {
            if forecast.opening.is_some() {
                r.supporting_data.push_str(&format!(" The 30-day low after reserves and scheduled cash flows is {} before new savings.",money(forecast.low)));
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
        rows.extend(crate::cash::alerts(&book, &currency));
    }
    if prefs.scheduling_enabled {
        rows.extend(crate::schedule::suggestions(pool, user_id, today).await?);
        rows.extend(crate::planning::patterns(pool, user_id, today).await?);
    }
    if prefs.goals_enabled {
        let linked = crate::schedule::linked(pool, user_id, today, &goals, &consent).await?;
        rows.retain(|r| {
            !r.key.starts_with("goal:at_risk:")
                || !linked
                    .iter()
                    .any(|l| l.sources.first() == r.sources.first())
        });
        rows.extend(linked);
    }
    Ok(rows)
}

fn paired_summary(name: &str, values: &[(Option<Decimal>, Option<Decimal>)]) -> Option<String> {
    let (mut a, mut b): (Vec<_>, Vec<_>) = values
        .iter()
        .filter_map(|&(a, b)| Some((a?, b?)))
        .filter(|&(a, b)| a > Decimal::ZERO && b > Decimal::ZERO)
        .unzip();
    let n = a.len();
    if !(5..=7).contains(&n) {
        return None;
    }
    let median = |v: &mut Vec<Decimal>| {
        v.sort();
        (v[(n - 1) / 2] + v[n / 2]) / Decimal::from(2)
    };
    Some(format!(
        "{name} {} to {} ({n} pairs)",
        median(&mut a),
        median(&mut b)
    ))
}

#[test]
fn matched_weeks_exclude_defaults_missing_and_outlier_influence() {
    let pair = (Some(Decimal::from(6)), Some(Decimal::from(7)));
    let mut days = vec![pair; 4];
    days.extend([(None, pair.1), (Some(Decimal::ZERO), pair.1)]);
    assert!(paired_summary("sleep", &days).is_none());
    days.push((pair.0, Some(Decimal::from(20))));
    assert_eq!(
        paired_summary("sleep", &days).unwrap(),
        "sleep 6 to 7 (5 pairs)"
    );
}

pub async fn visible(pool: &PgPool, id: Uuid) -> Result<Vec<Recommendation>, Error> {
    // Another worker can hold the lease, or a concurrent edit can invalidate publication.
    for delay in [0, 50, 150, 350, 750] {
        if delay > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        }
        refresh(pool, Some(id)).await?;
        let rows=sqlx::query_scalar::<_,sqlx::types::Json<Recommendation>>(
        "SELECT payload || jsonb_build_object('key',id) FROM insights
        WHERE user_id=$1 AND current_version AND valid_until>now()
        AND (status IN ('new','active','viewed') OR (status='snoozed' AND snooze_until<=now()))
        AND EXISTS(SELECT FROM intelligence_jobs j WHERE j.user_id=$1 AND j.daily_at>now()
            AND NOT ('all'=ANY(j.dirty) OR category=ANY(j.dirty)))
        ORDER BY CASE payload->>'urgency' WHEN 'action_needed' THEN 1 WHEN 'attention' THEN 2 ELSE 3 END,version DESC")
        .bind(id).fetch_all(pool).await?;
        if sqlx::query_scalar::<_,bool>("SELECT daily_at<=now() OR cardinality(dirty)>0 FROM intelligence_jobs WHERE user_id=$1").bind(id).fetch_one(pool).await? {continue}
        return crate::planning::rank(pool, id, rows.into_iter().map(|r| r.0).collect()).await;
    }
    Err(Error::PoolTimedOut)
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL DATABASE_URL"]
async fn queue_recovery() {
    assert_eq!(std::env::var("YEARCRAFT_DISPOSABLE_DB").as_deref(), Ok("1"));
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
    let ms = std::time::Duration::from_millis;
    let claim="UPDATE intelligence_jobs SET lease=gen_random_uuid(),retry_at=now()+interval '5 seconds' WHERE user_id=$1 RETURNING lease";
    let lease = sqlx::query_scalar::<_, Uuid>(claim)
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let check = async {
        tokio::time::sleep(ms(150)).await;
        sqlx::query_scalar::<_, bool>(
            "SELECT retry_at>now()+interval '20 seconds' FROM intelligence_jobs WHERE user_id=$1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
    };
    assert!(run_leased(&pool, id, lease, check, ms(15), ms(3000))
        .await
        .unwrap());
    for seconds in [15, 30] {
        let lease = sqlx::query_scalar::<_, Uuid>(claim)
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(matches!(
            run_leased(&pool, id, lease, std::future::pending(), ms(50), ms(10)).await,
            Err(Error::PoolTimedOut)
        ));
        let delay=sqlx::query_scalar::<_,i32>("SELECT ceil(extract(epoch FROM retry_at-now()))::int FROM intelligence_jobs WHERE user_id=$1 AND lease IS NULL").bind(id).fetch_one(&pool).await.unwrap();
        assert!((seconds - 2..=seconds).contains(&delay));
        assert!(!process(&pool, id, lease, &["all".into()]).await.unwrap());
    }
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
    let checkpoint = "SELECT last_success_at FROM intelligence_jobs WHERE user_id=$1";
    let published = sqlx::query_scalar::<_, DateTime<Utc>>(checkpoint)
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!refresh(&pool, Some(id)).await.unwrap());
    assert_eq!(
        published,
        sqlx::query_scalar::<_, DateTime<Utc>>(checkpoint)
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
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
    sqlx::query("UPDATE intelligence_jobs SET dirty=ARRAY['all'],lease=gen_random_uuid(),due_at=now(),retry_at=now()+interval '120 milliseconds' WHERE user_id=$1")
        .bind(id).execute(&pool).await.unwrap();
    let (first, second) = tokio::join!(visible(&pool, id), visible(&pool, id));
    assert_eq!(first.unwrap().len(), 1);
    assert!(
        sqlx::query_scalar::<_, DateTime<Utc>>(checkpoint)
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
            > published
    );
    assert_eq!(second.unwrap().len(), 1);
    let quiet = sqlx::query_scalar::<_, bool>(
        "SELECT planning_quiet(h,22,7) FROM unnest(ARRAY[0,6,7,21,22,23]) h ORDER BY h",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(quiet, [true, true, false, false, true, true]);
    let plan = crate::planning::day(&pool, id).await.unwrap();
    assert_eq!(plan.reviews.len(), 4);
    assert_eq!(
        plan.reviews
            .iter()
            .find(|r| r.period == "week")
            .unwrap()
            .focus_minutes,
        25
    );
    assert!(plan.brief.iter().any(|s| s.contains("Review")));
    let notice = plan.notices[0].id;
    use yearcraft_shared::planning::PlanChange;
    assert!(
        crate::planning::change(&pool, ids[1], PlanChange::Read(notice))
            .await
            .is_err()
    );
    crate::planning::change(&pool, id, PlanChange::Later(notice))
        .await
        .unwrap();
    assert!(crate::planning::day(&pool, id)
        .await
        .unwrap()
        .notices
        .iter()
        .any(|n| n.id == notice && n.waiting));
    let other = ids[1];
    for minutes in [15, 90, 35] {
        sqlx::query("WITH task AS (INSERT INTO tasks(user_id,title,completed,completed_at) VALUES($1,'Study',true,now()) RETURNING id)
        INSERT INTO focus_sessions(user_id,task_id,actual_minutes,started_at,ended_at) SELECT $1,id,$2,now()-interval '2 hours',now() FROM task")
        .bind(other).bind(minutes).execute(&pool).await.unwrap();
    }
    let median = |owner| {
        sqlx::query_scalar::<_, i64>("SELECT duration FROM comparable_minutes($1)")
            .bind(owner)
            .fetch_optional(&pool)
    };
    assert_eq!(median(other).await.unwrap(), Some(35));
    sqlx::query(
        "INSERT INTO focus_sessions(user_id,mode,actual_minutes,started_at,ended_at)
     SELECT $1,CASE WHEN n=6 THEN 'break' ELSE 'pomodoro' END,20,
     current_date-n+time '08:00',current_date-n+time '08:20' FROM generate_series(1,6) n",
    )
    .bind(other)
    .execute(&pool)
    .await
    .unwrap();
    let patterns = crate::planning::patterns(&pool, other, plan.today)
        .await
        .unwrap();
    assert_eq!(patterns.len(), 1);
    assert!(patterns[0].sources.len() >= 5);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM focus_sessions WHERE user_id=$1 AND mode='break' AND id=ANY($2)"
        )
        .bind(other)
        .bind(&patterns[0].sources)
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(median(id).await.unwrap(), None);
    sqlx::query("INSERT INTO tasks(user_id,title) SELECT $1,'Study' FROM generate_series(1,3)")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    refresh(&pool, Some(other)).await.unwrap();
    let stored = |owner| {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM effort_forecasts WHERE user_id=$1 AND predicted=35",
        )
        .bind(owner)
        .fetch_one(&pool)
    };
    assert_eq!(stored(other).await.unwrap(), 3);
    assert_eq!(stored(id).await.unwrap(), 0);
    sqlx::query("UPDATE effort_forecasts SET issued_at=now()-interval '1 hour' WHERE user_id=$1")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("WITH finished AS (UPDATE tasks SET completed=true,completed_at=now() WHERE user_id=$1 AND id IN (SELECT task_id FROM effort_forecasts WHERE user_id=$1) RETURNING id)
    INSERT INTO focus_sessions(user_id,task_id,actual_minutes,started_at,ended_at) SELECT $1,id,40,now()-interval '40 minutes',now() FROM finished").bind(other).execute(&pool).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM effort_results WHERE user_id=$1 AND observed-predicted=5"
        )
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap(),
        3
    );
    let pace_goal=sqlx::query_scalar::<_,Uuid>("INSERT INTO goals(user_id,title,target_date) VALUES($1,'Weekly practice',current_date+30) RETURNING id")
        .bind(other).fetch_one(&pool).await.unwrap();
    sqlx::query("INSERT INTO tasks(user_id,title,goal_id,completed,completed_at,estimate_minutes)
        SELECT $1,'Practice',$2,n>0,CASE WHEN n>0 THEN now()-(n*7-3)*interval '1 day' END,20 FROM generate_series(0,6) n")
        .bind(other).bind(pace_goal).execute(&pool).await.unwrap();
    let goals = db::list_goals(&pool, other).await.unwrap();
    let prefs = db::get_intelligence_prefs(&pool, other).await.unwrap();
    let today = crate::cash::day(&pool, other).await.unwrap();
    let linked = || crate::schedule::linked(&pool, other, today, &goals, &prefs);
    assert!(linked().await.unwrap().iter().any(|r| r
        .supporting_data
        .contains("six weeks of linked completions")));
    // Completions 4,11,18,25,32,39 days ago. Only day 39 was within seven days of execution.
    sqlx::query("INSERT INTO insights(user_id,rec_key,category,payload,valid_until,current_version,status,operation,result_id,executed_at)
        SELECT user_id,'practice:'||id,'goal',jsonb_build_object('title','Practice'),now(),false,'accepted','task',id,now()-interval '41 days'
        FROM tasks WHERE user_id=$1 AND goal_id=$2").bind(other).bind(pace_goal).execute(&pool).await.unwrap();
    let rate = |d: yearcraft_shared::planning::DayPlan| {
        d.outcomes
            .into_iter()
            .find(|s| s.starts_with("Recommendation follow-through"))
    };
    assert!(rate(crate::planning::day(&pool, other).await.unwrap())
        .unwrap()
        .contains("1 of 7"));
    assert!(rate(crate::planning::day(&pool, id).await.unwrap()).is_none());
    crate::planning::change(&pool, other, PlanChange::Reset)
        .await
        .unwrap();
    assert!(rate(crate::planning::day(&pool, other).await.unwrap()).is_none());
    assert!(linked()
        .await
        .unwrap()
        .iter()
        .any(|r| r.supporting_data.contains("No pace estimate")));
    sqlx::query("DELETE FROM tasks WHERE user_id=$1 AND goal_id=$2")
        .bind(other)
        .bind(pace_goal)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM goals WHERE user_id=$1 AND id=$2")
        .bind(other)
        .bind(pace_goal)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(median(other).await.unwrap(), None);
    assert_eq!(stored(other).await.unwrap(), 0);
    assert!(crate::planning::patterns(&pool, other, plan.today)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(visible(&pool, id).await.unwrap().len(), 1);
    assert!(visible(&pool, ids[1]).await.unwrap().is_empty());
    let overdue = Uuid::parse_str(&visible(&pool, id).await.unwrap()[0].key).unwrap();
    use crate::decision::apply;
    assert!(apply(&pool, ids[1], overdue, "dismissed", None)
        .await
        .is_err());
    apply(&pool, id, overdue, "viewed", None).await.unwrap();
    apply(&pool, id, overdue, "snoozed", None).await.unwrap();
    assert!(visible(&pool, id).await.unwrap().is_empty());
    sqlx::query(
        "UPDATE insights SET snooze_until=now()-interval '1 minute' WHERE user_id=$1 AND id=$2",
    )
    .bind(id)
    .bind(overdue)
    .execute(&pool)
    .await
    .unwrap();
    let day = visible(&pool, id).await.unwrap()[0]
        .as_of
        .unwrap()
        .to_string();
    apply(&pool, id, overdue, "event", Some(&day))
        .await
        .unwrap();
    apply(&pool, id, overdue, "event", Some(&day))
        .await
        .unwrap();
    assert_eq!(db::list_calendar_events(&pool, id).await.unwrap().len(), 1);
    assert!(apply(&pool, ids[1], overdue, "undo", None).await.is_err());
    apply(&pool, id, overdue, "undo", None).await.unwrap();
    apply(&pool, id, overdue, "undo", None).await.unwrap();
    assert!(db::list_calendar_events(&pool, id)
        .await
        .unwrap()
        .is_empty());
    let overdue = Uuid::parse_str(&visible(&pool, id).await.unwrap()[0].key).unwrap();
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
    apply(&pool, id, goal, "milestone", Some("Read chapter one"))
        .await
        .unwrap();
    assert_eq!(
        db::list_goals(&pool, id).await.unwrap()[0].milestones.len(),
        1
    );
    apply(&pool, id, goal, "undo", None).await.unwrap();
    assert!(db::list_goals(&pool, id).await.unwrap()[0]
        .milestones
        .is_empty());
    let goal = Uuid::parse_str(&visible(&pool, id).await.unwrap()[0].key).unwrap();
    // Force failure after the task insert and verify transaction rollback.
    sqlx::query("ALTER TABLE insights ADD CONSTRAINT reject_test_action CHECK (operation IS DISTINCT FROM 'task') NOT VALID").execute(&pool).await.unwrap();
    assert!(apply(&pool, id, goal, "accepted", None).await.is_err());
    sqlx::query("ALTER TABLE insights DROP CONSTRAINT reject_test_action")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db::list_tasks(&pool, id, None).await.unwrap().len(), 1);
    let (a, b) = tokio::join!(
        apply(&pool, id, goal, "accepted", None),
        apply(&pool, id, goal, "accepted", None)
    );
    a.unwrap();
    b.unwrap();
    assert!(apply(&pool, id, goal, "accepted", Some("Different task"))
        .await
        .is_err());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tasks WHERE user_id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    sqlx::query("UPDATE tasks SET title='Revised' WHERE user_id=$1 AND id=(SELECT result_id FROM insights WHERE user_id=$1 AND id=$2)").bind(id).bind(goal).execute(&pool).await.unwrap();
    assert!(apply(&pool, id, goal, "undo", None).await.is_err());
    sqlx::query("UPDATE goals SET progress=100 WHERE user_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(apply(&pool, id, goal, "accepted", None).await.is_err());
    sqlx::query(
        "INSERT INTO habits(user_id,name) SELECT $1,'Habit '||n FROM generate_series(1,3) n",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let active = visible(&pool, id).await.unwrap();
    let habit = Uuid::parse_str(
        &active
            .iter()
            .find(|r| r.category == yearcraft_shared::intelligence::InsightCategory::Habit)
            .unwrap()
            .key,
    )
    .unwrap();
    assert!(apply(&pool, id, habit, "routine", Some("0")).await.is_err());
    apply(&pool, id, habit, "routine", Some("3")).await.unwrap();
    apply(&pool, id, habit, "undo", None).await.unwrap();
    sqlx::query("INSERT INTO savings_goals(user_id,title,target_amount,target_date) VALUES($1,'Book',100,current_date+3)").bind(id).execute(&pool).await.unwrap();
    let finance = visible(&pool, id)
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.category == yearcraft_shared::intelligence::InsightCategory::Finance)
        .unwrap();
    let later = (finance.as_of.unwrap() + Duration::days(35)).to_string();
    let financial_id = Uuid::parse_str(&finance.key).unwrap();
    apply(&pool, id, financial_id, "deadline", Some(&later))
        .await
        .unwrap();
    apply(&pool, id, financial_id, "undo", None).await.unwrap();
    sqlx::query("DELETE FROM savings_goals WHERE user_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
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
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM planning_notices WHERE user_id=$1")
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
    let shared = Uuid::new_v4();
    for owner in &ids {
        sqlx::query("INSERT INTO private_notes(user_id,id,title,body,collection,pinned,favorite,archived) VALUES($1,$2,'Sample','Body','Test',false,false,false)").bind(owner).bind(shared).execute(&pool).await.unwrap();
        crate::study::change(
            &pool,
            *owner,
            yearcraft_shared::study::StudyChange::Log(yearcraft_shared::study::Entry {
                id: shared,
                title: "Sample".into(),
                kind: "Exam".into(),
                revision: 0,
                stage: "Exam".into(),
                note: String::new(),
                goal_id: None,
                project_id: None,
                due: Some(chrono::Utc::now().date_naive()),
                time: Some(chrono::NaiveTime::MIN),
            }),
        )
        .await
        .unwrap();
    }
    let remaining = |owner| {
        sqlx::query_scalar::<_,i64>("SELECT (SELECT count(*) FROM private_notes WHERE user_id=$1 AND id=$2)+(SELECT count(*) FROM learning_records WHERE user_id=$1 AND id=$2)+(SELECT count(*) FROM learning_steps WHERE user_id=$1 AND record_id=$2)").bind(owner).bind(shared).fetch_one(&pool)
    };
    for owner in ids {
        assert_eq!(remaining(owner).await.unwrap(), 3);
        sqlx::query("DELETE FROM users WHERE id=$1")
            .bind(owner)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(remaining(owner).await.unwrap(), 0);
        assert!(!refresh(&pool, Some(owner)).await.unwrap());
    }
}

#[tokio::test]
#[ignore]
async fn savings_prediction_lease_consent_and_deletion() {
    assert_eq!(std::env::var("YEARCRAFT_DISPOSABLE_DB").as_deref(), Ok("1"));
    let pool = db::create_pool(&std::env::var("DATABASE_URL").unwrap(), 5)
        .await
        .unwrap();
    db::run_migrations(&pool).await.unwrap();

    let email = format!("pred-{}@example.com", Uuid::new_v4());
    let user = db::create_user_with_preferences(&pool, &email, "test-hash", "Pred")
        .await
        .unwrap();
    let uid = user.id;
    let today = chrono::Utc::now().date_naive();
    let target_date = today + chrono::Duration::days(60);

    // Enable global + finance intelligence consent.
    sqlx::query(
        "INSERT INTO intelligence_prefs(user_id, enabled, finance_enabled)
         VALUES($1, true, true)
         ON CONFLICT (user_id) DO UPDATE SET enabled = true, finance_enabled = true",
    )
    .bind(uid)
    .execute(&pool)
    .await
    .unwrap();

    // Seed savings goal (target = 80,000; current = 32,000) and one real contribution (10,000).
    let goal = db::upsert_primary_savings_goal(
        &pool,
        uid,
        "Laptop",
        Decimal::from(80_000),
        Some(Decimal::from(32_000)),
        Some(target_date),
        false,
    )
    .await
    .unwrap();
    let acct_id: Uuid = sqlx::query_scalar(
        "INSERT INTO cash_accounts(user_id, name, balance, reserve)
         VALUES($1, 'Checking', 50000, 0)
         RETURNING id",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO savings_entries(user_id, id, account_id, goal_id, amount)
         VALUES($1, $2, $3, $4, 10000)",
    )
    .bind(uid)
    .bind(Uuid::new_v4())
    .bind(acct_id)
    .bind(goal.id)
    .execute(&pool)
    .await
    .unwrap();

    // Create active lease.
    let active_lease = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO intelligence_jobs(user_id, lease, retry_at)
         VALUES($1, $2, now() + interval '45 seconds')
         ON CONFLICT (user_id) DO UPDATE SET lease = $2, retry_at = now() + interval '45 seconds'",
    )
    .bind(uid)
    .bind(active_lease)
    .execute(&pool)
    .await
    .unwrap();

    // 1. Invalid lease MUST NOT insert any prediction.
    maintain_predictions(&pool, uid, Uuid::new_v4(), today)
        .await
        .unwrap();
    let count = |owner| {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM intelligence_predictions WHERE user_id = $1 AND category = 'savings'",
        )
        .bind(owner)
        .fetch_one(&pool)
    };
    assert_eq!(count(uid).await.unwrap(), 0);

    // 2. Active lease + consent + contribution persists a pace-based forecast (NOT target 80,000).
    maintain_predictions(&pool, uid, active_lease, today)
        .await
        .unwrap();
    let (model, predicted): (String, Decimal) = sqlx::query_as(
        "SELECT model_version, predicted_value FROM intelligence_predictions
         WHERE user_id = $1 AND category = 'savings'",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(model, "savings-pace-v1");
    assert_ne!(predicted, Decimal::from(80_000));
    assert_eq!(predicted, Decimal::from(52_000));

    // 3. Consent withdrawal purges derived predictions and blocks re-insertion.
    sqlx::query("UPDATE intelligence_prefs SET finance_enabled = false WHERE user_id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(count(uid).await.unwrap(), 0);
    maintain_predictions(&pool, uid, active_lease, today)
        .await
        .unwrap();
    assert_eq!(count(uid).await.unwrap(), 0);

    // 4. Deleting the user cascades cleanly.
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
}
