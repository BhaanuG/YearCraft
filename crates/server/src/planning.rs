use chrono::NaiveDate;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{intelligence::*, planning::*};

pub async fn rank(
    pool: &PgPool,
    id: Uuid,
    mut items: Vec<Recommendation>,
) -> Result<Vec<Recommendation>, Error> {
    let stats=sqlx::query_as::<_,(String,bool,i64,i64,i64,i64)>("SELECT i.category,i.decided_at>=now()-interval '30 days',
 count(*) FILTER(WHERE i.status IN ('accepted','modified')),count(*) FILTER(WHERE i.status='dismissed'),
 count(*) FILTER(WHERE i.status='snoozed'),count(*) FILTER(WHERE t.completed OR m.completed)
 FROM insights i LEFT JOIN planning_preferences p ON p.user_id=i.user_id
 LEFT JOIN tasks t ON t.user_id=$1 AND i.operation='task' AND t.id=i.result_id
 LEFT JOIN goal_milestones m ON m.user_id=$1 AND i.operation='milestone' AND m.id=i.result_id
 WHERE i.user_id=$1 AND coalesce(p.adaptive,true) AND i.undone_at IS NULL AND i.decided_at>greatest(now()-interval '90 days',p.reset_at)
 AND NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=$1 AND (NOT enabled OR (i.operation='task' AND NOT scheduling_enabled)))
 AND i.decided_at<=now() GROUP BY i.category,2").bind(id).fetch_all(pool).await?;
    let score = |r: &Recommendation| {
        let groups = stats
            .iter()
            .filter(|s| {
                serde_json::to_value(r.category)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .as_ref()
                    == Some(&s.0)
            })
            .fold([0i64; 8], |mut groups, s| {
                let start = if s.1 { 0 } else { 4 };
                groups[start..start + 4].copy_from_slice(&[s.2, s.3, s.4, s.5]);
                groups
            });
        recent_weight(groups)
    };
    items.sort_by_key(|r| std::cmp::Reverse((r.urgency, score(r))));
    for r in &mut items {
        let n = score(r);
        if n != 0 {
            r.assumptions.push_str(&format!(" Within this priority, your 90-day category feedback (extra weight for 3+ decisions in the last 30 days, completion does not prove impact) is {n:+} (range −5 to +5)."))
        }
    }
    Ok(items)
}

pub async fn patterns(
    pool: &PgPool,
    id: Uuid,
    today: NaiveDate,
) -> Result<Vec<Recommendation>, Error> {
    let mut rows = vec![];
    let upcoming=sqlx::query_as::<_,(Uuid,String,NaiveDate)>("SELECT id,title,due_date FROM tasks WHERE user_id=$1 AND NOT completed AND due_date BETWEEN $2 AND $2::date+2 ORDER BY due_date,priority DESC LIMIT 3").bind(id).bind(today).fetch_all(pool).await?;
    for (task, title, due) in upcoming {
        rows.push(Recommendation {
            key: format!("due:{task}:{due}"),
            sources: vec![task],
            as_of: Some(today),
            routine_limit: None,
            category: InsightCategory::Scheduling,
            urgency: InsightUrgency::Attention,
            title: format!("{title} is due {due}"),
            observation: "This task is still open.".into(),
            supporting_data: format!("Recorded deadline {due}"),
            reason: "Check prerequisites and reserve time before the deadline.".into(),
            action: RecommendationAction::OpenModule {
                href: "/Today".into(),
                label: "Review task".into(),
            },
            suggested_action_label: "Review task".into(),
            assumptions: "Due dates use your local calendar.".into(),
            module_href: "/Today".into(),
        });
    }
    let sample=sqlx::query_as::<_,(i32,i64,i64,i64,Vec<Uuid>)>("WITH sample AS (
 SELECT f.id,f.actual_minutes,f.interruptions,f.started_at AT TIME ZONE coalesce(e.timezone,p.timezone) local_start
 FROM focus_sessions f JOIN user_preferences p USING(user_id) LEFT JOIN user_environment_prefs e USING(user_id)
 LEFT JOIN planning_preferences a USING(user_id)
 WHERE f.user_id=$1 AND coalesce(a.adaptive,true) AND f.started_at>greatest(now()-interval '42 days',a.reset_at) AND f.ended_at BETWEEN f.started_at AND now() AND f.mode<>'break' AND f.actual_minutes>0)
 SELECT (extract(hour FROM local_start)::int/4)*4,count(*),sum(interruptions),sum(actual_minutes),array_agg(id)
 FROM sample GROUP BY 1 HAVING count(*)>=5 AND count(DISTINCT local_start::date)>=3 ORDER BY sum(actual_minutes) DESC,1 LIMIT 1").bind(id).fetch_optional(pool).await?;
    if let Some((hour, n, pauses, minutes, sources)) = sample {
        rows.push(Recommendation{key:format!("focus:window:{hour}"),sources,as_of:Some(today),routine_limit:None,category:InsightCategory::Scheduling,urgency:InsightUrgency::Info,
 title:format!("Try a focus block between {hour:02}:00 and {:02}:00",hour+4),observation:format!("{minutes} minutes across {n} sessions starting in this window, with {pauses} recorded pauses."),supporting_data:"Most logged minutes among four-hour windows with five sessions on at least three days in the last six weeks.".into(),reason:"Try the same time for a similar task and compare interruptions.".into(),action:RecommendationAction::OpenModule{href:"/Focus".into(),label:"Open Focus".into()},suggested_action_label:"Open Focus".into(),assumptions:"A common work time may reflect availability. It does not measure quality or prove this is your best time.".into(),module_href:"/Focus".into()});
    }
    Ok(rows)
}
pub async fn day(pool: &PgPool, id: Uuid) -> Result<DayPlan, Error> {
    let prefs = yearcraft_db::get_intelligence_prefs(pool, id).await?;
    let (today,zone,hour,local_time)=sqlx::query_as::<_,(NaiveDate,String,i32,chrono::NaiveTime)>("SELECT (now() AT TIME ZONE zone)::date,zone,extract(hour FROM now() AT TIME ZONE zone)::int,(now() AT TIME ZONE zone)::time FROM (SELECT coalesce(e.timezone,p.timezone,'UTC') zone FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE user_id=$1) z").bind(id).fetch_one(pool).await?;
    let options = sqlx::query_scalar::<_, sqlx::types::Json<Options>>(
        "SELECT to_jsonb(p) FROM planning_preferences p WHERE user_id=$1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .map(|o| o.0)
    .unwrap_or(Options {
        adaptive: true,
        alerts: true,
        push: false,
        quiet_start: 22,
        quiet_end: 7,
    });
    let quiet = sqlx::query_scalar("SELECT planning_quiet($1,$2,$3)")
        .bind(hour)
        .bind(options.quiet_start)
        .bind(options.quiet_end)
        .fetch_one(pool)
        .await?;
    let mut d = DayPlan {
        today,
        options,
        quiet,
        brief: vec![],
        notices: vec![],
        reviews: vec![],
        outcomes: vec![],
        today_free: None,
        week_free: None,
        workload: 0,
        unknown: 0,
        targets: vec![],
    };
    if !prefs.enabled {
        return Ok(d);
    }
    let mut opening = None;
    if prefs.scheduling_enabled {
        let tasks=sqlx::query_scalar::<_,String>("SELECT title||coalesce(' · due '||due_date,'') FROM tasks WHERE user_id=$1 AND NOT completed ORDER BY due_date<=$2 DESC NULLS LAST,priority DESC,due_date LIMIT 2").bind(id).bind(today).fetch_all(pool).await?;
        let event=sqlx::query_scalar::<_,String>("SELECT title||coalesce(' · '||to_char(start_time,'HH24:MI'),' · all day') FROM calendar_events WHERE user_id=$1 AND event_date=$2 AND (all_day OR end_time IS NULL OR end_time>=(now() AT TIME ZONE $3)::time OR end_time<=start_time) ORDER BY start_time NULLS FIRST LIMIT 1").bind(id).bind(today).bind(&zone).fetch_optional(pool).await?;
        if let Some(e) = event {
            d.brief.push(format!("Calendar · {e}"))
        }
        d.brief
            .extend(tasks.into_iter().map(|t| format!("Priority · {t}")));
        if let Some(room) = crate::schedule::room(pool, id, today).await? {
            d.today_free = Some(room.today);
            d.week_free = Some(room.week);
            opening = room.opening;
        }
        let effort=sqlx::query_as::<_,(Option<String>,Option<String>,Option<i64>)>("SELECT coalesce(p.name,g.project),g.title,CASE WHEN coalesce(t.estimate_minutes,h.duration)>coalesce(f.mins,0) THEN coalesce(t.estimate_minutes,h.duration)-coalesce(f.mins,0) END
 FROM tasks t LEFT JOIN comparable_minutes($1) h ON h.label=lower(trim(t.title)) LEFT JOIN projects p ON p.user_id=$1 AND p.id=t.project_id LEFT JOIN goals g ON g.user_id=$1 AND g.id=t.goal_id AND $2
 LEFT JOIN (SELECT task_id,sum(actual_minutes) mins FROM focus_sessions WHERE user_id=$1 AND ended_at<=now() AND mode<>'break' GROUP BY task_id) f ON f.task_id=t.id
 WHERE t.user_id=$1 AND NOT t.completed").bind(id).bind(prefs.goals_enabled).fetch_all(pool).await?;
        let mut groups = std::collections::BTreeMap::<String, (i64, i64)>::new();
        for (project, goal, minutes) in effort {
            if let Some(n) = minutes {
                d.workload += n
            } else {
                d.unknown += 1
            }
            for name in [
                project.map(|s| format!("Project · {s}")),
                goal.map(|s| format!("Goal · {s}")),
            ]
            .into_iter()
            .flatten()
            {
                let group = groups.entry(name).or_default();
                group.0 += minutes.unwrap_or_default();
                group.1 += i64::from(minutes.is_none());
            }
        }
        d.targets = groups.into_iter().map(|(s, (a, b))| (s, a, b)).collect();
        d.reviews=sqlx::query_scalar::<_,sqlx::types::Json<Review>>("SELECT to_jsonb(r)||jsonb_build_object('details',coalesce((SELECT jsonb_object_agg(key,value) FROM jsonb_each_text(r.details)),'{}'::jsonb)) FROM period_reviews r WHERE user_id=$1 ORDER BY ends_before DESC,period LIMIT 100").bind(id).fetch_all(pool).await?.into_iter().map(|v|v.0).collect();
    }
    if prefs.wellness_enabled {
        let dates: Vec<_> = d
            .reviews
            .iter()
            .filter(|r| r.period == "week")
            .map(|r| r.starts_on)
            .collect();
        let summaries = sqlx::query_as::<_, (chrono::NaiveDate, i64, String)>(
            "SELECT monday,count(m.mood),string_agg(coalesce(m.mood,'—'),' · ' ORDER BY n)
             FROM unnest($2::date[]) AS weeks(monday) CROSS JOIN generate_series(0,6) AS days(n)
             LEFT JOIN daily_moods m ON m.user_id=$1 AND m.logged_on=monday+n GROUP BY monday",
        )
        .bind(id)
        .bind(dates)
        .fetch_all(pool)
        .await?;
        for r in d.reviews.iter_mut().filter(|r| r.period == "week") {
            if let Some((_, count, line)) = summaries.iter().find(|s| s.0 == r.starts_on) {
                r.details.insert(
                    format!("Mood · {count}/7 days (Mon–Sun, — unlogged)"),
                    line.clone(),
                );
            }
        }
    }
    for index in 0..d.reviews.len() {
        let (earlier, rest) = d.reviews.split_at_mut(index + 1);
        let current = &mut earlier[index];
        if let Some(previous) = rest
            .iter()
            .find(|old| old.period == current.period && old.ends_before == current.starts_on)
        {
            let priority = |r: &Review| {
                r.details
                    .get("High priority completions")
                    .and_then(|n| n.parse::<i64>().ok())
            };
            if let (Some(a), Some(b)) = (priority(current), priority(previous)) {
                current.details.insert(
                    "Change in high priority completions from prior period".into(),
                    format!("{:+}", a - b),
                );
            }
        }
    }
    if prefs.finance_enabled {
        let book = crate::cash::book(pool, id).await?;
        if let Some((date, i)) = book
            .forecast(rust_decimal::Decimal::ZERO)
            .items
            .into_iter()
            .find(|(day, i)| book.rules[*i].kind != "income" && (*day - today).num_days() < 7)
        {
            d.brief
                .push(format!("Payment · {} due {date}", book.rules[i].name))
        }
    }
    if prefs.goals_enabled {
        if let Some(goal)=sqlx::query_scalar::<_,String>("SELECT title||coalesce(' · due '||target_date,'') FROM goals WHERE user_id=$1 AND progress<100 ORDER BY target_date LIMIT 1").bind(id).fetch_optional(pool).await?{d.brief.push(format!("Goal · {goal}"))}
    }
    if prefs.habits_enabled {
        if let Some(h) = yearcraft_db::list_habits(pool, id, today)
            .await?
            .into_iter()
            .filter(|h| {
                h.active && h.needs_checkin() && h.prompt_at.is_none_or(|t| t <= local_time)
            })
            .min_by_key(|h| (h.prompt_at.is_none(), h.prompt_at))
        {
            let mut prompt = format!("Optional habit · {}", h.name);
            if let Some(time) = h.prompt_at {
                prompt.push_str(&format!(" · from {}", time.format("%H:%M")));
            }
            if let Some(target) = h.recorded_target.or(h.quantity_target) {
                let unit = h
                    .recorded_unit
                    .as_ref()
                    .or(h.unit.as_ref())
                    .map(String::as_str)
                    .unwrap_or_default();
                prompt.push_str(&format!(
                    " · {} of {target} {unit}",
                    h.quantity.unwrap_or(0)
                ));
            }
            if let Some((start, end)) = opening {
                let until = if end.date() == today {
                    end.format("%H:%M").to_string()
                } else {
                    "midnight".to_string()
                };
                prompt.push_str(&format!(
                    " · Next calendar gap {}–{until} within working hours",
                    start.format("%H:%M")
                ));
            } else if d.today_free == Some(0) {
                prompt.push_str(" · No gap left in working hours. Another day is fine.")
            }
            d.brief.push(prompt)
        }
    }
    d.notices=sqlx::query_scalar::<_,sqlx::types::Json<Notice>>("SELECT jsonb_build_object('id',n.id,'title',coalesce(i.payload->>'title',replace(n.topic,':',' · ')),'date',(n.created_at AT TIME ZONE $2)::date,'read',read_at IS NOT NULL,'waiting',remind_at>now(),'active',n.insight_id IS NULL OR (i.current_version AND i.valid_until>now() AND (i.status IN ('new','active','viewed') OR i.snooze_until<=now()) IS TRUE)) FROM planning_notices n LEFT JOIN insights i ON i.user_id=$1 AND i.id=n.insight_id WHERE n.user_id=$1 ORDER BY n.created_at DESC LIMIT 100").bind(id).bind(zone).fetch_all(pool).await?.into_iter().map(|v|v.0).collect();
    d.outcomes=sqlx::query_scalar("SELECT (payload->>'title')||' · '||i.status||' · '||i.operation||' executed'||CASE WHEN i.undone_at IS NOT NULL THEN ' · undone' WHEN t.completed OR m.completed THEN ' · work completed' ELSE '' END||CASE WHEN g.progress=100 THEN ' · goal reached' ELSE '' END
 FROM insights i LEFT JOIN tasks t ON t.user_id=$1 AND t.id=i.result_id AND i.operation='task' AND $2
 LEFT JOIN goal_milestones m ON m.user_id=$1 AND m.id=i.result_id AND i.operation='milestone' AND $3
 LEFT JOIN goals g ON g.user_id=$1 AND g.id=coalesce(t.goal_id,m.goal_id) AND $3
 WHERE i.user_id=$1 AND executed_at IS NOT NULL AND (operation<>'task' OR $2) ORDER BY executed_at DESC LIMIT 10").bind(id).bind(prefs.scheduling_enabled).bind(prefs.goals_enabled).fetch_all(pool).await?;
    if prefs.scheduling_enabled && d.options.adaptive {
        let follow_through=sqlx::query_scalar::<_,String>("WITH actions AS (
            SELECT DISTINCT ON (t.id) t.id,i.executed_at,t.completed_at,g.id AS goal,g.progress
            FROM insights i JOIN tasks t ON t.user_id=$1 AND t.id=i.result_id
            LEFT JOIN planning_preferences p ON p.user_id=$1
            LEFT JOIN goals g ON g.user_id=$1 AND g.id=t.goal_id AND $2
            WHERE i.user_id=$1 AND i.operation='task' AND i.undone_at IS NULL
              AND i.executed_at>greatest(now()-interval '90 days',p.reset_at)
              AND i.executed_at<=now()-interval '168 hours'
              AND ((NOT t.completed AND t.completed_at IS NULL) OR
                   (t.completed AND t.completed_at BETWEEN i.executed_at AND now()))
            ORDER BY t.id,i.executed_at)
            SELECT format('Recommendation follow-through: %s of %s retained tasks created 7–90 days ago are complete with a recorded finish within 168 hours.%s Current records exclude undone or deleted tasks and cannot establish impact.',
                count(*) FILTER(WHERE completed_at<=executed_at+interval '168 hours'),count(*),
                CASE WHEN count(DISTINCT goal)>=3 THEN format(' %s of %s distinct linked goals are now marked complete.',
                    count(DISTINCT goal) FILTER(WHERE progress=100),count(DISTINCT goal)) ELSE '' END)
            FROM actions HAVING count(*)>=3").bind(id).bind(prefs.goals_enabled).fetch_optional(pool).await?;
        d.outcomes.extend(follow_through);
        let summary = sqlx::query_scalar::<_,String>("SELECT format('Recorded focus only (180 days, %s completed estimates). Mean absolute error %s min vs %s using latest completion. RMSE %s min. Signed bias %s min (positive means overestimate). Unrecorded work is unknown.',count(*),round(avg(abs(predicted-observed)),1),round(avg(abs(last_minutes-observed)),1),round(sqrt(avg(power((predicted-observed)::numeric,2))),1),round(avg(predicted-observed),1)) FROM effort_results WHERE user_id=$1 HAVING count(*)>=3").bind(id).fetch_optional(pool).await?;
        d.outcomes.extend(summary);
    }
    Ok(d)
}
pub async fn change(pool: &PgPool, id: Uuid, action: PlanChange) -> Result<(), Error> {
    match action {
        PlanChange::Options(o)
            if (0..24).contains(&o.quiet_start) && (0..24).contains(&o.quiet_end) =>
        {
            sqlx::query("INSERT INTO planning_preferences(user_id,adaptive,alerts,push,quiet_start,quiet_end) VALUES($1,$2,$3,$4,$5,$6)
 ON CONFLICT(user_id) DO UPDATE SET adaptive=$2,alerts=$3,push=$4,quiet_start=$5,quiet_end=$6,reset_at=CASE WHEN NOT $2 THEN now() ELSE planning_preferences.reset_at END").bind(id).bind(o.adaptive).bind(o.alerts).bind(o.push&&o.alerts).bind(o.quiet_start).bind(o.quiet_end).execute(pool).await?;
        }
        PlanChange::Reset => {
            sqlx::query("INSERT INTO planning_preferences(user_id,reset_at) VALUES($1,now()) ON CONFLICT(user_id) DO UPDATE SET reset_at=now()").bind(id).execute(pool).await?;
        }
        PlanChange::Read(key) | PlanChange::Later(key) => {
            sqlx::query("UPDATE planning_notices SET read_at=CASE WHEN $3 THEN now() END,remind_at=CASE WHEN $3 THEN remind_at ELSE now()+interval '1 day' END,pushed_at=CASE WHEN $3 THEN pushed_at END WHERE user_id=$1 AND id=$2 RETURNING id").bind(id).bind(key).bind(matches!(action,PlanChange::Read(_))).fetch_one(pool).await?;
        }
        PlanChange::Reflect {
            period,
            starts_on,
            text,
        } if text.chars().count() <= 4000 => {
            sqlx::query("UPDATE period_reviews SET reflection=$4 WHERE user_id=$1 AND period=$2 AND starts_on=$3 RETURNING period").bind(id).bind(period).bind(starts_on).bind(text).fetch_one(pool).await?;
        }
        _ => return Err(Error::RowNotFound),
    }
    Ok(())
}
