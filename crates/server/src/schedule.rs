use chrono::{Duration, NaiveDate, NaiveDateTime};
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{
    intelligence::Recommendation,
    schedule::{self, capacity, gaps, opening, Availability, Effort, Span},
};
async fn availability(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
    days: i32,
) -> Result<Option<Availability>, Error> {
    let Some((zone,pause))=sqlx::query_as::<_,(String,i32)>("SELECT coalesce(e.timezone,p.timezone,'UTC'),h.pause FROM work_hours h
        JOIN user_preferences p USING(user_id) LEFT JOIN user_environment_prefs e USING(user_id) WHERE h.user_id=$1").bind(id).fetch_optional(pool).await? else{return Ok(None)};
    // Skip offset transitions rather than promise a wall-clock slot that may not exist.
    let shifts=sqlx::query_as::<_,Span>("WITH hours AS (
        SELECT ($2::date+n)+starts AS a, ($2::date+n+(ends<starts)::int)+ends AS b
        FROM work_hours CROSS JOIN generate_series(-1,$4::int-1) n WHERE user_id=$1
        AND strpos(weekdays,extract(isodow FROM $2::date+n)::int::text)>0)
        SELECT greatest(a,date_trunc('minute',now() AT TIME ZONE $3)+interval '20 minutes'),b FROM hours
        WHERE b>(now() AT TIME ZONE $3)+interval '20 minutes'
        AND (b AT TIME ZONE $3)-(a AT TIME ZONE $3)=b-a
        AND (a AT TIME ZONE $3) AT TIME ZONE $3=a AND (b AT TIME ZONE $3) AT TIME ZONE $3=b ORDER BY a")
        .bind(id).bind(today).bind(&zone).bind(days).fetch_all(pool).await?;
    let events=sqlx::query_as::<_,(Uuid,NaiveDateTime,NaiveDateTime,Option<Uuid>)>("SELECT id,
        event_date+coalesce(start_time,time '00:00'),event_date+(all_day OR end_time IS NULL OR end_time<=start_time)::int+coalesce(end_time,time '00:00'),task_id
        FROM calendar_events WHERE user_id=$1 AND category<>'reminder' AND event_date BETWEEN $2::date-1 AND $2::date+$3::int ORDER BY 2")
        .bind(id).bind(today).bind(days).fetch_all(pool).await?;
    let now = sqlx::query_scalar::<_, NaiveDateTime>("SELECT now() AT TIME ZONE $1")
        .bind(&zone)
        .fetch_one(pool)
        .await?;
    let busy = events.iter().map(|e| (e.1, e.2)).collect::<Vec<_>>();
    let (free, conflict) = gaps(shifts, &busy, Duration::minutes(pause.into()));
    Ok(Some(Availability {
        free,
        pause,
        zone,
        conflict,
        now,
        events,
    }))
}

pub struct Room {
    pub today: i64,
    pub week: i64,
    pub opening: Option<Span>,
}
pub async fn room(pool: &PgPool, id: Uuid, today: NaiveDate) -> Result<Option<Room>, Error> {
    Ok(availability(pool, id, today, 7).await?.map(|w| {
        let minutes = |days| {
            capacity(
                &w.free,
                (today + Duration::days(days)).and_time(chrono::NaiveTime::MIN),
                w.pause.into(),
            )
        };
        Room {
            today: minutes(1),
            week: minutes(7),
            opening: opening(&w.free, today),
        }
    }))
}

pub async fn suggestions(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
) -> Result<Vec<Recommendation>, Error> {
    let Some(windows) = availability(pool, id, today, 7).await? else {
        return Ok(vec![]);
    };
    let work=sqlx::query_as::<_,(Uuid,String,Option<NaiveDate>,Option<i32>,Option<i64>,i64,bool)>("WITH focus AS (
        SELECT task_id,sum(actual_minutes) mins FROM focus_sessions WHERE user_id=$1 AND task_id IS NOT NULL AND mode<>'break' AND actual_minutes>0 AND ended_at BETWEEN started_at AND now() GROUP BY task_id),
        typical AS (SELECT * FROM comparable_minutes($1))
        SELECT t.id,t.title,t.due_date,t.estimate_minutes,typical.duration,coalesce(f.mins,0),coalesce(NOT d.completed,false)
        FROM tasks t LEFT JOIN focus f ON t.id=f.task_id LEFT JOIN typical ON lower(trim(t.title))=typical.label
        LEFT JOIN tasks d ON d.id=t.prerequisite AND d.user_id=$1
        WHERE t.user_id=$1 AND NOT t.completed ORDER BY t.due_date NULLS LAST,t.priority DESC,t.id")
        .bind(id).fetch_all(pool).await?;
    let choices=sqlx::query_as::<_,(i32,Vec<Uuid>)>("SELECT extract(hour FROM ev.start_time)::int,array_agg(ev.id ORDER BY ev.id)
          FROM insights i JOIN calendar_events ev ON ev.user_id=$1 AND ev.id=i.result_id
          LEFT JOIN planning_preferences p ON p.user_id=i.user_id
          WHERE i.user_id=$1 AND i.operation='event' AND i.category='scheduling' AND ev.task_id IS NOT NULL
          AND ev.start_time IS NOT NULL AND i.undone_at IS NULL AND coalesce(p.adaptive,true)
          AND i.executed_at>greatest(now()-interval '90 days',p.reset_at)
          GROUP BY 1 HAVING count(*)>=5 AND count(DISTINCT ev.event_date)>=3
          ORDER BY count(*) DESC,1 LIMIT 1").bind(id).fetch_optional(pool).await?;
    Ok(schedule::suggestions(today, windows, work, choices))
}
pub async fn linked(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
    goals: &[yearcraft_shared::GoalItem],
    prefs: &yearcraft_shared::intelligence::IntelligencePreferences,
) -> Result<Vec<Recommendation>, Error> {
    let mut out = vec![];
    let links = sqlx::query_as::<_, (Uuid, Option<Uuid>, Option<Uuid>, Option<String>)>(
        "SELECT id,habit_id,savings_id,project FROM goals WHERE user_id=$1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let mut windows = None;
    let tasks = if prefs.scheduling_enabled {
        sqlx::query_as::<_,Effort>("SELECT t.goal_id,t.id,least(t.due_date,g.target_date),t.completed,coalesce(t.estimate_minutes,CASE WHEN typical.duration BETWEEN 1 AND 1440 THEN typical.duration::int END),coalesce(sum(f.actual_minutes),0),t.prerequisite
 FROM tasks t LEFT JOIN comparable_minutes($1) typical ON lower(trim(t.title))=typical.label LEFT JOIN goals g ON g.id=t.goal_id AND g.user_id=$1 LEFT JOIN focus_sessions f ON f.user_id=$1 AND f.task_id=t.id AND f.mode<>'break' AND f.actual_minutes>0 AND f.ended_at BETWEEN f.started_at AND now()
 WHERE t.user_id=$1 GROUP BY t.id,g.target_date,typical.duration ORDER BY t.priority DESC,t.id").bind(id).fetch_all(pool).await?
    } else {
        vec![]
    };
    if let Some(days) = goals
        .iter()
        .filter(|g| g.progress < 100 && tasks.iter().any(|t| t.0 == Some(g.id)))
        .map(|g| {
            g.target_date
                .map_or(365, |d| ((d - today).num_days() + 1).clamp(1, 365) as i32)
        })
        .max()
    {
        windows = availability(pool, id, today, days).await?;
    }
    for g in goals.iter().filter(|g| g.progress < 100) {
        let Some((_, habit, savings, project)) = links.iter().find(|l| l.0 == g.id) else {
            continue;
        };
        let habit = if let Some(h) = habit.filter(|_| prefs.habits_enabled) {
            let n=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM habit_logs WHERE user_id=$1 AND habit_id=$2 AND completed AND logged_on BETWEEN $3::date-6 AND $3").bind(id).bind(h).bind(today).fetch_one(pool).await?;
            Some((h, n))
        } else {
            None
        };
        let savings = if let Some(s) = savings.filter(|_| prefs.finance_enabled) {
            let remaining=sqlx::query_scalar::<_,rust_decimal::Decimal>("SELECT greatest(target_amount-current_amount,0) FROM savings_goals WHERE user_id=$1 AND id=$2").bind(id).bind(s).fetch_one(pool).await?;
            Some((s, remaining))
        } else {
            None
        };
        out.extend(
            schedule::linked_goal(
                today,
                g,
                &tasks,
                windows.as_ref(),
                habit,
                savings,
                project.as_deref(),
            )
            .map_err(|e| Error::Protocol(e.into()))?,
        );
    }
    Ok(out)
}
