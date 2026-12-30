use chrono::NaiveDate;
use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{
    intelligence::{InsightCategory, Recommendation, RecommendationAction},
    validation::validate_title,
};

pub async fn apply(
    pool: &PgPool,
    user: Uuid,
    id: Uuid,
    status: &str,
    value: Option<&str>,
) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    // Serialize decisions with publication and source invalidation.
    let dirty = sqlx::query_scalar::<_, Vec<String>>(
        "SELECT dirty FROM intelligence_jobs WHERE user_id=$1 FOR UPDATE",
    )
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    if status == "undo" {
        let ok = sqlx::query_scalar::<_, bool>("SELECT undo_insight($1,$2)")
            .bind(user)
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        if !ok {
            return Err(Error::RowNotFound);
        }
        return tx.commit().await;
    }
    let kind = if status == "accepted" { "task" } else { status };
    // A successful write can invalidate the suggestion itself. Acknowledge only
    // exact replays, never a different edit sent against the same version.
    let replay=sqlx::query_scalar::<_,bool>("SELECT CASE operation
        WHEN 'task' THEN result_snapshot->>'title'=coalesce($4,payload->'action'->>'title')
            AND EXISTS(SELECT FROM tasks t WHERE t.user_id=$1 AND t.id=result_id AND to_jsonb(t)=result_snapshot)
        WHEN 'milestone' THEN result_snapshot->>'title'=coalesce($4,payload->'action'->>'title')
        WHEN 'event' THEN (result_snapshot->>'event_date'||CASE WHEN result_snapshot->>'start_time' IS NULL THEN '' ELSE 'T'||left(result_snapshot->>'start_time',5) END)=$4
        WHEN 'routine' THEN result_snapshot->>'target_per_week'=$4
        WHEN 'deadline' THEN result_snapshot->>'target_date'=$4 END IS TRUE
        FROM insights WHERE user_id=$1 AND id=$2 AND operation=$3 AND undone_at IS NULL")
        .bind(user).bind(id).bind(kind).bind(value.map(str::trim)).fetch_optional(&mut *tx).await?;
    if let Some(same) = replay {
        return if same {
            Ok(())
        } else {
            Err(Error::RowNotFound)
        };
    }
    let (record, previous, category) =
        sqlx::query_as::<_, (sqlx::types::Json<Recommendation>, String, String)>(
            "SELECT payload,status,category FROM insights WHERE user_id=$1 AND id=$2
        AND current_version AND valid_until>clock_timestamp() AND undone_at IS NULL
        AND (status<>'snoozed' OR snooze_until<=clock_timestamp()) FOR UPDATE",
        )
        .bind(user)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if dirty.iter().any(|a| a == "all" || a == &category) {
        return Err(Error::RowNotFound);
    }
    if !matches!(previous.as_str(), "new" | "active" | "viewed" | "snoozed") {
        return Err(Error::RowNotFound);
    }
    if matches!(kind, "dismissed" | "snoozed" | "viewed") {
        sqlx::query("UPDATE insights SET status=$3, decided_at=CASE WHEN $3<>'viewed' THEN now() ELSE decided_at END,
            viewed_at=coalesce(viewed_at,now()),snooze_until=CASE WHEN $3='snoozed' THEN now()+interval '24 hours' END
            WHERE user_id=$1 AND id=$2").bind(user).bind(id).bind(kind).execute(&mut *tx).await?;
        return tx.commit().await;
    }
    let rec = record.0;
    let source = rec.sources.first().copied().ok_or(Error::RowNotFound)?;
    let invalid = Error::RowNotFound;
    let mut before = None;
    let mut outcome = "modified";
    let (result, snapshot): (Uuid, serde_json::Value) = match (kind, rec.category) {
        ("task" | "milestone", InsightCategory::Goal) => {
            let RecommendationAction::CreateTask { title, due_date } = rec.action else {
                return Err(invalid);
            };
            let name = validate_title(
                value.unwrap_or(&title),
                if kind == "task" { 280 } else { 200 },
            )
            .map_err(|_| Error::RowNotFound)?;
            if kind == "task" {
                if name == title {
                    outcome = "accepted"
                }
                sqlx::query_as(
                    "INSERT INTO tasks AS t(user_id,title,due_date,goal_id) SELECT $1,$2,$3,id
                    FROM goals WHERE user_id=$1 AND id=$4 AND NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=$1 AND NOT scheduling_enabled) RETURNING t.id,to_jsonb(t)",
                )
                .bind(user)
                .bind(name)
                .bind(due_date)
                .bind(source)
                .fetch_one(&mut *tx)
                .await?
            } else {
                sqlx::query_as(
                    "INSERT INTO goal_milestones AS m(user_id,title,goal_id) SELECT $1,$2,id
                    FROM goals WHERE user_id=$1 AND id=$3 RETURNING m.id,to_jsonb(m)",
                )
                .bind(user)
                .bind(name)
                .bind(source)
                .fetch_one(&mut *tx)
                .await?
            }
        }
        ("event", InsightCategory::Finance)
            if matches!(rec.action, RecommendationAction::CashReview { .. }) =>
        {
            let date = value
                .ok_or(invalid)?
                .parse::<NaiveDate>()
                .map_err(|_| Error::RowNotFound)?;
            let today = rec.as_of.ok_or(Error::RowNotFound)?;
            if date < today || date > today + chrono::Duration::days(365) {
                return Err(Error::RowNotFound);
            }
            sqlx::query_as("INSERT INTO calendar_events AS e(user_id,title,event_date) SELECT $1,'Review financial plan',$2
                WHERE NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=$1 AND NOT scheduling_enabled) RETURNING e.id,to_jsonb(e)").bind(user).bind(date).fetch_one(&mut *tx).await?
        }
        ("event", InsightCategory::Scheduling) => {
            if let RecommendationAction::Schedule { starts, minutes } = rec.action {
                let choice = value.ok_or(invalid)?;
                if !starts.iter().any(|s| s == choice) {
                    return Err(Error::RowNotFound);
                }
                let start = chrono::NaiveDateTime::parse_from_str(choice, "%Y-%m-%dT%H:%M")
                    .map_err(|_| Error::RowNotFound)?;
                sqlx::query_as("INSERT INTO calendar_events AS ev(user_id,title,event_date,start_time,end_time,task_id,all_day,category)
                    SELECT $1,left(t.title,200),$3::timestamp::date,$3::timestamp::time,($3::timestamp+$4::int*interval '1 minute')::time,t.id,false,'focus'
                    FROM tasks t JOIN user_preferences p USING(user_id) LEFT JOIN user_environment_prefs e USING(user_id)
                    WHERE t.user_id=$1 AND t.id=$2 AND NOT t.completed AND $3::timestamp > (clock_timestamp() AT TIME ZONE coalesce(e.timezone,p.timezone))
                    RETURNING ev.id,to_jsonb(ev)").bind(user).bind(source).bind(start).bind(minutes).fetch_one(&mut *tx).await?
            } else {
                let day = value
                    .ok_or(invalid)?
                    .parse::<NaiveDate>()
                    .map_err(|_| Error::RowNotFound)?;
                sqlx::query_as("INSERT INTO calendar_events AS e(user_id,title,event_date)
                SELECT $1,'Review overdue tasks',$2 FROM tasks WHERE user_id=$1 AND id=$3 AND NOT completed
                AND $2 >= $4 AND $2 <= $4::date+365 RETURNING e.id,to_jsonb(e)")
                .bind(user).bind(day).bind(source).bind(rec.as_of).fetch_one(&mut *tx).await?
            }
        }
        ("routine", InsightCategory::Habit) => {
            let target = value
                .ok_or(invalid)?
                .parse::<i16>()
                .map_err(|_| Error::RowNotFound)?;
            let old=sqlx::query_scalar::<_,i16>("SELECT target_per_week FROM habits WHERE user_id=$1 AND id=$2 AND active FOR UPDATE")
                .bind(user).bind(source).fetch_one(&mut *tx).await?;
            if !(1..old).contains(&target) {
                return Err(Error::RowNotFound);
            }
            before = Some(old.to_string());
            sqlx::query_as("UPDATE habits h SET target_per_week=$3 WHERE user_id=$1 AND id=$2 RETURNING h.id,to_jsonb(h)")
                .bind(user).bind(source).bind(target).fetch_one(&mut *tx).await?
        }
        ("deadline", InsightCategory::Finance) => {
            let day = value
                .ok_or(invalid)?
                .parse::<NaiveDate>()
                .map_err(|_| Error::RowNotFound)?;
            let old=sqlx::query_scalar::<_,NaiveDate>("SELECT target_date FROM savings_goals WHERE user_id=$1 AND id=$2 AND target_date IS NOT NULL FOR UPDATE")
                .bind(user).bind(source).fetch_one(&mut *tx).await?;
            if day <= old
                || Some(day) <= rec.as_of
                || day > NaiveDate::from_ymd_opt(9999, 12, 31).unwrap()
            {
                return Err(Error::RowNotFound);
            }
            before = Some(old.to_string());
            sqlx::query_as("UPDATE savings_goals g SET target_date=$3,updated_at=now() WHERE user_id=$1 AND id=$2 RETURNING g.id,to_jsonb(g)")
                .bind(user).bind(source).bind(day).fetch_one(&mut *tx).await?
        }
        _ => return Err(invalid),
    };
    sqlx::query("UPDATE insights SET status=$3,operation=$4,result_id=$5,result_snapshot=$6,previous_value=$7,
        task_id=CASE WHEN $4='task' THEN $5 END,executed_at=now(),decided_at=now(),viewed_at=coalesce(viewed_at,now())
        WHERE user_id=$1 AND id=$2").bind(user).bind(id).bind(outcome).bind(kind).bind(result).bind(snapshot).bind(before).execute(&mut *tx).await?;
    tx.commit().await
}
