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

struct Availability {
    free: Vec<Span>,
    pause: i32,
    zone: String,
    conflict: bool,
    now: NaiveDateTime,
    events: Vec<(Uuid, NaiveDateTime, NaiveDateTime, Option<Uuid>)>,
}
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
fn opening(free: &[Span], today: NaiveDate) -> Option<Span> {
    let midnight = today.succ_opt()?.and_time(chrono::NaiveTime::MIN);
    free.iter()
        .map(|&(a, b)| (a, b.min(midnight)))
        .find(|(a, b)| a.date() == today && (*b - *a).num_minutes() > 0)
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
    let Some(Availability {
        free,
        pause,
        zone,
        conflict,
        now,
        events,
    }) = availability(pool, id, today, 7).await?
    else {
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
    if let Some((task, title, minutes, mut starts, total, logged, booked, learned)) = candidate {
        let choices=sqlx::query_as::<_,(i32,Vec<Uuid>)>("SELECT extract(hour FROM ev.start_time)::int,array_agg(ev.id ORDER BY ev.id)
          FROM insights i JOIN calendar_events ev ON ev.user_id=$1 AND ev.id=i.result_id
          LEFT JOIN planning_preferences p ON p.user_id=i.user_id
          WHERE i.user_id=$1 AND i.operation='event' AND i.category='scheduling' AND ev.task_id IS NOT NULL
          AND ev.start_time IS NOT NULL AND i.undone_at IS NULL AND coalesce(p.adaptive,true)
          AND i.executed_at>greatest(now()-interval '90 days',p.reset_at)
          GROUP BY 1 HAVING count(*)>=5 AND count(DISTINCT ev.event_date)>=3
          ORDER BY count(*) DESC,1 LIMIT 1").bind(id).fetch_optional(pool).await?;
        if let Some((hour, events)) = choices {
            starts.sort_by_key(|s| (s[..10].to_owned(), s[11..13].parse::<i32>() != Ok(hour)));
            rec.assumptions.push_str(&format!(" Within each day, starts around {hour:02}:00 appear first where available, based on {} approved blocks on at least three dates in the past 90 days.",events.len()));
            rec.sources.extend(events);
        }
        rec.sources.insert(0, task);
        rec.key = format!("schedule:block:{task}:{today}:{logged}:{booked}:{total}");
        rec.title = format!("Plan {minutes} minutes for {title}");
        rec.supporting_data.push_str(&format!(
            " {total} minutes estimated from {}, {logged} focused, {booked} scheduled.",
            if learned {
                "recorded focus on at least three same-title completions over 180 days (median, or latest if three or more scored forecasts favor it). Unlogged work is unknown"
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

type Effort = (
    Option<Uuid>,
    Uuid,
    Option<NaiveDate>,
    bool,
    Option<i32>,
    i64,
    Option<Uuid>,
);

// Pull each prerequisite ahead of its earliest dependent. Shared ancestors consume time once.
fn sequence(tasks: &[Effort], goal: Uuid, end: NaiveDate) -> Option<Vec<&Effort>> {
    use std::collections::{HashMap, HashSet};
    let by_id = tasks.iter().map(|t| (t.1, t)).collect::<HashMap<_, _>>();
    let mut roots = tasks
        .iter()
        .filter(|t| !t.3 && (t.0 == Some(goal) || t.2.is_some_and(|d| d <= end)))
        .collect::<Vec<_>>();
    roots.sort_by_key(|t| (t.2.unwrap_or(end).min(end), t.0 == Some(goal)));
    let mut seen = HashSet::new();
    let mut order = vec![];
    for mut t in roots {
        let mut chain = vec![];
        while !t.3 && !seen.contains(&t.1) {
            if chain.len() >= tasks.len() {
                return None;
            }
            chain.push(t);
            let Some(id) = t.6 else { break };
            t = *by_id.get(&id)?;
        }
        for step in chain.into_iter().rev() {
            seen.insert(step.1);
            order.push(step)
        }
    }
    Some(order)
}

impl Availability {
    fn finish(
        &self,
        from: NaiveDateTime,
        until: NaiveDateTime,
        minutes: i64,
    ) -> Option<NaiveDateTime> {
        if minutes == 0 {
            return Some(from);
        }
        let available = |at| capacity(&self.free, at, self.pause.into());
        let target = available(from) + minutes;
        if available(until) < target {
            return None;
        }
        let mut lo = from;
        let mut hi = until;
        while (hi - lo).num_minutes() > 1 {
            let mid = lo + Duration::minutes((hi - lo).num_minutes() / 2);
            if available(mid) >= target {
                hi = mid
            } else {
                lo = mid
            }
        }
        Some(hi)
    }
    fn reservation(
        &self,
        task: Uuid,
        from: NaiveDateTime,
        end: NaiveDateTime,
        limit: i64,
    ) -> (i64, NaiveDateTime) {
        let mut cursor = from;
        let mut total = 0;
        for e in self.events.iter().filter(|e| e.3 == Some(task)) {
            let start = cursor.max(e.1);
            let used = (end.min(e.2) - start)
                .num_minutes()
                .max(0)
                .min(limit - total);
            if used > 0 {
                total += used;
                cursor = start + Duration::minutes(used)
            }
            if total == limit {
                break;
            }
        }
        (total, cursor)
    }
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
    let pace = if tasks.iter().any(|t| t.0.is_some() && !t.3) {
        sqlx::query_as::<_,(Uuid,NaiveDate,i64)>("WITH observed AS (
          SELECT t.goal_id, (t.completed_at AT TIME ZONE coalesce(e.timezone,p.timezone))::date AS day
          FROM tasks t JOIN user_preferences p USING(user_id) LEFT JOIN user_environment_prefs e USING(user_id)
          LEFT JOIN planning_preferences a USING(user_id)
          WHERE t.user_id=$1 AND t.goal_id IS NOT NULL AND t.completed AND coalesce(a.adaptive,true)
          AND t.completed_at>greatest(now()-interval '44 days',a.reset_at) AND t.completed_at<=now())
          SELECT goal_id,$2::date-7*(1+(($2::date-day-1)/7)) AS start_day,count(*)
          FROM observed WHERE day BETWEEN $2::date-42 AND $2::date-1 GROUP BY goal_id,start_day ORDER BY start_day")
            .bind(id).bind(today).fetch_all(pool).await?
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
        let mut sources = vec![g.id];
        let mut evidence = vec![];
        let mut risk = g.target_date.is_some_and(|d| d < today);
        let mut next = String::from("Define the next small deliverable");
        let done = g.milestones.iter().filter(|m| m.completed).count();
        if !g.milestones.is_empty() {
            sources.extend(g.milestones.iter().map(|m| m.id));
            evidence.push(format!(
                "{done} of {} milestones complete",
                g.milestones.len()
            ));
            if let Some(m) = g.milestones.iter().find(|m| !m.completed) {
                next = format!("Work on {}", m.title)
            }
        }
        let work = tasks
            .iter()
            .filter(|t| t.0 == Some(g.id))
            .collect::<Vec<_>>();
        if !work.is_empty() {
            sources.extend(work.iter().map(|t| t.1));
            let remaining = work.iter().filter(|t| !t.3).count();
            if remaining > 0 {
                let weeks: Vec<_> = pace
                    .iter()
                    .filter(|p| p.0 == g.id)
                    .map(|p| (p.1, Some(rust_decimal::Decimal::from(p.2))))
                    .collect();
                if let Some(rate) = yearcraft_shared::accuracy::weekly_pace(&weeks, today) {
                    let periods = (rust_decimal::Decimal::from(remaining) / rate.central).ceil();
                    let method = if rate.median_won {
                        "three-week median"
                    } else {
                        "last week"
                    };
                    evidence.push(format!("Limited evidence from six weeks of linked completions. At {} tasks per week ({method}), allow roughly {periods} weeks for {remaining} open tasks of comparable size. This pace assumes unchanged scope. Calendar limits and prerequisites may delay completion",rate.central));
                } else {
                    evidence.push("No pace estimate. Personalization and six consecutive weeks of linked completions are needed".into());
                }
            }
            let horizon = today + Duration::days(364);
            let end = g.target_date.unwrap_or(horizon).min(horizon);
            let mut competing = 0;
            let mut minutes = 0i64;
            let mut reserved = 0i64;
            let mut unknown = 0;
            let Some(order) = sequence(&tasks, g.id, end) else {
                return Err(Error::Protocol("Invalid task dependency".into()));
            };
            let mut finishes = std::collections::HashMap::new();
            let mut cursor = windows.as_ref().map(|w| w.now);
            let mut last = cursor;
            let mut missed = false;
            let mut dependencies = 0;
            for t in order {
                let predecessor = t.6.and_then(|id| finishes.get(&id).copied());
                if predecessor.is_some() {
                    dependencies += 1
                }
                let own = t.0 == Some(g.id);
                if !own {
                    sources.push(t.1)
                }
                let cutoff = t.2.unwrap_or(end).min(end);
                match t.4 {
                    Some(n) if i64::from(n) > t.5 => {
                        let left = i64::from(n) - t.5;
                        let mut booked = 0;
                        if let (Some(w), Some(start)) = (&windows, cursor) {
                            let release = predecessor.unwrap_or(w.now);
                            let until = (end + Duration::days(1)).and_time(chrono::NaiveTime::MIN);
                            let due = (cutoff + Duration::days(1)).and_time(chrono::NaiveTime::MIN);
                            let (credit, reserved_until) = w.reservation(t.1, release, due, left);
                            booked = credit;
                            let free_start = if left == credit {
                                start
                            } else {
                                start.max(release)
                            };
                            cursor = w.finish(free_start, until, left - credit);
                            if let Some(done) = cursor {
                                let finish = if left == credit {
                                    reserved_until
                                } else {
                                    done.max(reserved_until)
                                };
                                finishes.insert(t.1, finish);
                                last = last.max(Some(finish));
                                missed |= finish > due && t.2.is_some_and(|d| d <= end);
                            }
                        }
                        if own {
                            minutes += left - booked;
                            reserved += booked;
                        } else {
                            competing += left - booked;
                        }
                    }
                    _ => unknown += 1,
                }
            }
            evidence.push(format!("{} of {} tasks complete, {} productive minutes recorded, {reserved} min reserved and {minutes} min still to schedule, {unknown} including other dated tasks need estimates",work.iter().filter(|t|t.3).count(),work.len(),work.iter().map(|t|t.5).sum::<i64>()));
            if unknown > 0 {
                next = "Review remaining estimates in Today".into()
            }
            if let Some(w) = &windows {
                let room = capacity(
                    &w.free,
                    (end + Duration::days(1)).and_time(chrono::NaiveTime::MIN),
                    w.pause.into(),
                );
                evidence.push(format!(
                    "{room} unbooked minutes through {end}. Other work due by then needs at least {competing} minutes"
                ));
                evidence.push(format!("{dependencies} unfinished prerequisite links. Each prerequisite is counted once before dependent work."));
                if missed || (cursor.is_none() && g.target_date.is_some_and(|d| d <= horizon)) {
                    risk = true;
                    next = "Review the earliest deadline and clear prerequisites first".into();
                    evidence.push(
                        "This order misses a deadline. Review task dates or reduce scope.".into(),
                    );
                }
                if unknown == 0 && minutes + reserved > 0 {
                    if let Some(finish) = last.filter(|_| cursor.is_some()) {
                        evidence.push(format!(
                            "Estimated completion by {} in this order",
                            (finish - Duration::seconds(1)).date()
                        ));
                    } else {
                        evidence.push(format!("This order needs more availability beyond {end}"))
                    }
                }
            } else {
                evidence.push("Set working hours in Today to compare capacity".into())
            }
        }
        if let Some(h) = habit.filter(|_| prefs.habits_enabled) {
            let (n,skips,logged)=sqlx::query_as::<_,(i64,i64,i64)>("SELECT count(*) FILTER (WHERE completed AND NOT skipped),count(*) FILTER (WHERE skipped),count(*) FROM habit_logs WHERE user_id=$1 AND habit_id=$2 AND logged_on BETWEEN $3::date-6 AND $3").bind(id).bind(h).bind(today).fetch_one(pool).await?;
            sources.push(h);
            evidence.push(if logged==0 {"No linked habit entries in seven days. Progress is unknown".into()}else{format!("{n} recorded completions and {skips} intentional skips across {logged} linked habit entries in seven days")});
        }
        if let Some(s) = savings.filter(|_| prefs.finance_enabled) {
            let remaining=sqlx::query_scalar::<_,rust_decimal::Decimal>("SELECT greatest(target_amount-current_amount,0) FROM savings_goals WHERE user_id=$1 AND id=$2").bind(id).bind(s).fetch_one(pool).await?;
            sources.push(s);
            evidence.push(format!("{remaining} left to fund in your account currency"));
            if remaining > rust_decimal::Decimal::ZERO && g.target_date.is_some_and(|d| d <= today)
            {
                risk = true;
                next = "Review the funding gap before committing".into()
            }
        }
        if evidence.is_empty() {
            continue;
        }
        if let Some(project) = project {
            evidence.push(format!("Project {project}"))
        }
        if let Some(date) = g.target_date {
            evidence.push(format!("Target {date}"))
        }
        out.push(Recommendation{key:format!("linked:{}:{risk}",g.id),sources,category:InsightCategory::Goal,as_of:Some(today),routine_limit:None,
 urgency:if risk{InsightUrgency::Attention}else{InsightUrgency::Info},title:format!("Plan for {}",g.title),
 observation:if risk{"Review the deadline or available resources before adding more work.".into()}else{"Check the linked work before choosing a next step.".into()},
 supporting_data:evidence.join(". "),reason:format!("{next}. A smaller checkpoint can make the remaining work easier to track."),
 assumptions:"Capacity excludes bookings and breaks. Linked bookings count toward estimates. This estimate assumes flexible tasks with dated work through the target or next 365 days counted first. Prerequisites run first. Only bookings after their completion count. Independent undated work is excluded. This is one possible order. Missing estimates use recorded focus on at least three same-title completions over 180 days (median, or latest if three or more scored forecasts favor it). Unlogged work is unknown. Personalization must be enabled to infer effort. Missing durations limit this estimate.".into(),
 suggested_action_label:"Create next-step task".into(),action:RecommendationAction::CreateTask{title:next,due_date:Some(today)},module_href:format!("/Goals/{}",g.id)});
    }
    Ok(out)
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
    assert_eq!(opening(&free, a.date()), Some((a, t(30))));
    assert_eq!(opening(&free[1..], a.date()), None);
    assert_eq!(opening(&[(a, t(240))], a.date()), Some((a, t(120))));
    assert_eq!(slots(&free, 60, t(240)), ["2027-01-02T00:10"]);
    assert!(slots(&free, 60, t(120)).is_empty());
}
#[test]
fn competing_work_crosses_week_and_overnight_bookings_are_clipped() {
    let day = NaiveDate::from_ymd_opt(2028, 2, 20).unwrap();
    let now = day.and_hms_opt(23, 0, 0).unwrap();
    let later = now + Duration::days(9);
    let task = Uuid::nil();
    let w = Availability {
        zone: "UTC".into(),
        pause: 10,
        now,
        conflict: false,
        free: vec![
            (now, now + Duration::minutes(60)),
            (later, later + Duration::minutes(60)),
        ],
        events: vec![
            (task, now, now + Duration::hours(2), Some(task)),
            (task, now, now + Duration::minutes(20), Some(task)),
        ],
    };
    let midnight = now + Duration::hours(1);
    assert_eq!(w.reservation(task, now, midnight, 120).0, 60);
    assert_eq!(w.reservation(task, midnight, midnight, 120).0, 0);
    let end = later + Duration::hours(1);
    assert_eq!(w.finish(now, end, 60), Some(midnight));
    assert_eq!(w.finish(now, end, 61), Some(later + Duration::minutes(1)));
    assert_eq!(w.finish(now, end, 121), None);
    assert_eq!(w.finish(midnight, end, 60), Some(end));
}
#[test]
fn dependency_order_includes_undated_ancestors_once() {
    let id = Uuid::from_u128;
    let date = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    let mut tasks = vec![
        (
            Some(id(1)),
            id(2),
            Some(date),
            false,
            Some(20),
            0,
            Some(id(4)),
        ),
        (Some(id(1)), id(3), None, false, None, 0, Some(id(4))),
        (None, id(4), None, false, Some(45), 0, Some(id(5))),
        (None, id(5), None, false, Some(5), 0, None),
    ];
    assert_eq!(
        sequence(&tasks, id(1), date)
            .unwrap()
            .iter()
            .map(|t| t.1)
            .collect::<Vec<_>>(),
        [id(5), id(4), id(2), id(3)]
    );
    tasks[3].6 = Some(id(2));
    assert!(sequence(&tasks, id(1), date).is_none());
    tasks[2].3 = true;
    assert_eq!(sequence(&tasks, id(1), date).unwrap().len(), 2);
}
