use chrono::{Duration, NaiveDate, NaiveDateTime};
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::intelligence::{
    InsightCategory, InsightUrgency, Recommendation, RecommendationAction,
};

type Span = (NaiveDateTime, NaiveDateTime);

fn gaps(shifts: Vec<Span>, busy: &[Span], pause: Duration) -> (Vec<Span>, bool) {
    let mut free = vec![];
    let mut conflict = false;
    for (start, end) in shifts {
        let mut cursor = start;
        let mut last = start;
        for &(a, b) in busy {
            if b <= start || a >= end {
                continue;
            }
            conflict |= a < last;
            last = last.max(b);
            if cursor < a {
                free.push((cursor, a))
            }
            cursor = cursor.max(b + pause);
        }
        if cursor < end {
            free.push((cursor, end))
        }
    }
    (free, conflict)
}

fn capacity(free: &[Span], until: NaiveDateTime, pause: i64) -> i64 {
    free.iter()
        .map(|&(a, b)| {
            let n = (b.min(until) - a).num_minutes().max(0);
            n / (60 + pause) * 60 + (n % (60 + pause)).min(60)
        })
        .sum()
}

fn slots(free: &[Span], minutes: i64, until: NaiveDateTime) -> Vec<String> {
    let mut starts = vec![];
    for &(mut a, b) in free {
        while a + Duration::minutes(minutes) <= b.min(until) && starts.len() < 12 {
            starts.push(a.format("%Y-%m-%dT%H:%M").to_string());
            a += Duration::minutes(minutes.max(30));
        }
    }
    starts
}

pub async fn suggestions(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
) -> Result<Vec<Recommendation>, Error> {
    let Some((zone,pause))=sqlx::query_as::<_,(String,i32)>("SELECT coalesce(e.timezone,p.timezone,'UTC'),h.pause FROM work_hours h
        JOIN user_preferences p USING(user_id) LEFT JOIN user_environment_prefs e USING(user_id) WHERE h.user_id=$1").bind(id).fetch_optional(pool).await? else{return Ok(vec![])};
    // Skip offset transitions rather than promise a wall-clock slot that may not exist.
    let shifts=sqlx::query_as::<_,Span>("WITH hours AS (
        SELECT ($2::date+n)+starts AS a, ($2::date+n+(ends<starts)::int)+ends AS b
        FROM work_hours CROSS JOIN generate_series(-1,6) n WHERE user_id=$1
        AND strpos(weekdays,extract(isodow FROM $2::date+n)::int::text)>0)
        SELECT greatest(a,date_trunc('minute',now() AT TIME ZONE $3)+interval '20 minutes'),b FROM hours
        WHERE b>(now() AT TIME ZONE $3)+interval '20 minutes'
        AND (b AT TIME ZONE $3)-(a AT TIME ZONE $3)=b-a
        AND (a AT TIME ZONE $3) AT TIME ZONE $3=a AND (b AT TIME ZONE $3) AT TIME ZONE $3=b ORDER BY a")
        .bind(id).bind(today).bind(&zone).fetch_all(pool).await?;
    let events=sqlx::query_as::<_,(Uuid,NaiveDateTime,NaiveDateTime,Option<Uuid>)>("SELECT id,
        event_date+coalesce(start_time,time '00:00'),event_date+(all_day OR end_time IS NULL OR end_time<=start_time)::int+coalesce(end_time,time '00:00'),task_id
        FROM calendar_events WHERE user_id=$1 AND event_date BETWEEN $2::date-1 AND $2::date+7 ORDER BY 2")
        .bind(id).bind(today).fetch_all(pool).await?;
    let now = sqlx::query_scalar::<_, NaiveDateTime>("SELECT now() AT TIME ZONE $1")
        .bind(&zone)
        .fetch_one(pool)
        .await?;
    let busy = events.iter().map(|e| (e.1, e.2)).collect::<Vec<_>>();
    let (free, conflict) = gaps(shifts, &busy, Duration::minutes(pause.into()));
    let work=sqlx::query_as::<_,(Uuid,String,Option<NaiveDate>,Option<i32>,Option<i64>,i64,bool)>("WITH focus AS (
        SELECT task_id,sum(actual_minutes) mins FROM focus_sessions WHERE user_id=$1 AND task_id IS NOT NULL AND mode<>'break' AND actual_minutes>0 AND ended_at BETWEEN started_at AND now() GROUP BY task_id),
        typical AS (SELECT lower(trim(title)) label,percentile_disc(0.5) WITHIN GROUP(ORDER BY mins) duration FROM tasks JOIN focus ON task_id=id
        WHERE user_id=$1 AND completed AND completed_at>=now()-interval '180 days' GROUP BY 1 HAVING count(*)>=3)
        SELECT t.id,t.title,t.due_date,t.estimate_minutes,typical.duration,coalesce(f.mins,0),coalesce(NOT d.completed,false)
        FROM tasks t LEFT JOIN focus f ON t.id=f.task_id LEFT JOIN typical ON lower(trim(t.title))=typical.label
        LEFT JOIN tasks d ON d.id=t.prerequisite AND d.user_id=$1
        WHERE t.user_id=$1 AND NOT t.completed ORDER BY t.due_date NULLS LAST,t.priority DESC,t.id")
        .bind(id).fetch_all(pool).await?;
    let horizon = (today + Duration::days(8)).and_time(chrono::NaiveTime::MIN);
    let available = capacity(&free, horizon, pause.into());
    let mut demand = 0;
    let mut missing = 0;
    let mut blocked = 0;
    let mut pressure = None;
    let mut candidate = None;
    let mut ids = vec![];
    for (task, title, date, estimate, history, logged, waiting) in work {
        ids.push(task);
        let Some(total) = estimate.map(i64::from).or(history) else {
            missing += 1;
            continue;
        };
        let booked = events
            .iter()
            .filter(|e| {
                e.3 == Some(task) && e.2 > now && date.is_none_or(|d| d < today || e.1.date() <= d)
            })
            .map(|e| (e.2 - e.1.max(now)).num_minutes())
            .sum::<i64>();
        if total <= logged {
            missing += 1;
            continue;
        }
        let left = (total - logged - booked).max(0);
        if left == 0 {
            continue;
        }
        let mut until = date
            .filter(|d| *d >= today && *d < today + Duration::days(7))
            .map(|d| (d + Duration::days(1)).and_time(chrono::NaiveTime::MIN))
            .unwrap_or(horizon);
        if date.is_some_and(|d| d < today + Duration::days(7)) {
            demand += left;
            let room = capacity(&free, until, pause.into());
            if demand > room && pressure.is_none() {
                pressure = Some(format!(
                    "By {} the plan needs {demand} minutes but only {room} fit.",
                    until.date() - Duration::days(1)
                ))
            }
        }
        if waiting {
            blocked += 1;
            continue;
        }
        if candidate.is_some() {
            continue;
        }
        if !free.iter().any(|(a, _)| *a < until) && until < horizon {
            until = horizon;
            pressure = Some(format!(
                "No available block before {}. A later start would miss the deadline.",
                date.unwrap_or(today)
            ))
        }
        let minutes = left.min(60).min(
            free.iter()
                .map(|(a, b)| (*b.min(&until) - *a).num_minutes())
                .max()
                .unwrap_or(0),
        );
        if minutes > 0 {
            let options = slots(&free, minutes, until);
            if !options.is_empty() {
                candidate = Some((
                    task,
                    title,
                    minutes,
                    options,
                    total,
                    logged,
                    booked,
                    estimate.is_none(),
                ))
            }
        }
    }
    if ids.is_empty() && !conflict {
        return Ok(vec![]);
    }
    ids.extend(events.iter().map(|e| e.0));
    let mut rec=Recommendation{
        key:format!("schedule:capacity:{today}"),sources:ids,as_of:Some(today),routine_limit:None,category:InsightCategory::Scheduling,
        urgency:if pressure.is_some()||conflict{InsightUrgency::Attention}else{InsightUrgency::Info},
        title:"Review the next seven shifts".into(),
        observation:pressure.clone().unwrap_or_else(||format!("{available} minutes available. Known work due this week or overdue needs {demand} more minutes.")),
        supporting_data:format!("{zone} · {pause} minute breaks after commitments and each hour. {missing} tasks need fresh estimates. {blocked} await prerequisites."),
        reason:if conflict{"Calendar commitments overlap during working hours. Review these before adding work."}else{"Confirm one block at a time. The next suggestion uses the remaining space."}.into(),
        assumptions:"Seven days of shift starts. Repeated hours and clock changes are excluded. Focus minutes count as work. Unestimated work is excluded from totals.".into(),
        suggested_action_label:"Review estimates".into(),action:RecommendationAction::OpenModule{href:"/Today".into(),label:"Review estimates".into()},module_href:"/Today".into()
    };
    if let Some((task, title, minutes, starts, total, logged, booked, learned)) = candidate {
        rec.sources.insert(0, task);
        rec.key = format!("schedule:block:{task}:{today}:{logged}:{booked}:{total}");
        rec.title = format!("Plan {minutes} minutes for {title}");
        rec.supporting_data.push_str(&format!(
            " {total} minutes estimated from {}, {logged} focused, {booked} scheduled.",
            if learned {
                "the median of at least three same-title completions over 180 days"
            } else {
                "your entry"
            }
        ));
        rec.action = RecommendationAction::Schedule {
            starts,
            minutes: minutes as i32,
        };
        rec.suggested_action_label = "Choose a calendar block".into();
    } else if missing == 0 && blocked == 0 && !conflict && demand == 0 {
        return Ok(vec![]);
    }
    Ok(vec![rec])
}

#[test]
fn conflicts_and_overnight() {
    let a = NaiveDate::from_ymd_opt(2027, 1, 1)
        .unwrap()
        .and_hms_opt(22, 0, 0)
        .unwrap();
    let t = |n| a + Duration::minutes(n);
    let (free, conflict) = gaps(
        vec![(a, t(240))],
        &[(t(30), t(80)), (t(60), t(120))],
        Duration::minutes(10),
    );
    assert!(conflict);
    assert_eq!(capacity(&free, t(240), 10), 130);
    assert_eq!(slots(&free, 60, t(240)), ["2027-01-02T00:10"]);
    assert!(slots(&free, 60, t(120)).is_empty());
}
