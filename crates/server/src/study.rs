use sqlx::{types::Json, Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::study::{StudyChange, StudyQueue, Topic};

pub async fn queue(pool: &PgPool, owner: Uuid) -> Result<StudyQueue, Error> {
    let today = crate::cash::day(pool, owner).await?;
    let topics=sqlx::query_scalar::<_,Json<Topic>>("SELECT to_jsonb(t)||jsonb_build_object('minutes',(
 SELECT coalesce(sum(f.actual_minutes),0) FROM focus_sessions f WHERE f.user_id=$1 AND f.task_id=t.id
 AND f.ended_at BETWEEN f.started_at AND now() AND f.actual_minutes>0 AND f.mode<>'break'))
 FROM tasks t WHERE user_id=$1 AND study_stage IS NOT NULL AND NOT study_closed ORDER BY due_date,study_until,CASE recall WHEN 'again' THEN 0 WHEN 'hard' THEN 1 ELSE 2 END,title")
 .bind(owner).fetch_all(pool).await?.into_iter().map(|row|row.0).collect();
    let projects = sqlx::query_as(
        "SELECT id,name FROM projects WHERE user_id=$1 AND NOT archived ORDER BY name",
    )
    .bind(owner)
    .fetch_all(pool)
    .await?;
    let records=sqlx::query_scalar::<_,Json<yearcraft_shared::study::Record>>("SELECT to_jsonb(r)||totals.data||jsonb_build_object('steps',(
 SELECT jsonb_agg(to_jsonb(s)||jsonb_build_object('due_date',t.due_date,'completed',t.completed,'start_time',e.start_time,'event_date',e.event_date,'focused',(
 SELECT coalesce(sum(actual_minutes),0) FROM focus_sessions WHERE user_id=$1 AND task_id=t.id AND mode<>'break' AND ended_at BETWEEN started_at AND now() AND actual_minutes>0
 )) ORDER BY s.revision DESC) FROM learning_steps s
 LEFT JOIN tasks t ON t.user_id=$1 AND t.id=s.task_id LEFT JOIN calendar_events e ON e.user_id=$1 AND e.id=s.event_id
 WHERE s.user_id=$1 AND s.record_id=r.id))
 FROM learning_records r CROSS JOIN LATERAL (
 SELECT jsonb_build_object('topics',count(*) FILTER(WHERE t.recall IS NULL),
 'studied',count(*) FILTER(WHERE t.recall IS NULL AND t.completed),
 'reviews',count(*) FILTER(WHERE t.recall IS NOT NULL AND t.completed),
 'minutes',coalesce(sum((SELECT sum(f.actual_minutes) FROM focus_sessions f
 WHERE f.user_id=$1 AND f.task_id=t.id AND f.mode<>'break' AND f.actual_minutes>0 AND f.ended_at BETWEEN f.started_at AND now())),0)) data
 FROM tasks t WHERE t.user_id=$1 AND t.course_id=r.id AND t.study_stage IS NOT NULL
 ) totals WHERE r.user_id=$1 ORDER BY r.title,r.id").bind(owner).fetch_all(pool).await?.into_iter().map(|row|row.0).collect();
    Ok(StudyQueue {
        today,
        topics,
        records,
        projects,
    })
}

pub async fn change(pool: &PgPool, owner: Uuid, input: StudyChange) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    match input {
        StudyChange::Log(entry) => {
            if !entry.valid() {
                return Err(Error::RowNotFound);
            }
            let rev: i32 = if entry.revision == 0 {
                sqlx::query_scalar("INSERT INTO learning_records(user_id,id,kind,title,goal_id,project_id)
 SELECT $1,$2,$3,$4,$5,$6 WHERE ($5::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$5))
 AND ($6::uuid IS NULL OR EXISTS(SELECT FROM projects WHERE user_id=$1 AND id=$6 AND NOT archived))
 ON CONFLICT DO NOTHING RETURNING revision")
 .bind(owner).bind(entry.id).bind(&entry.kind).bind(entry.title.trim()).bind(entry.goal_id).bind(entry.project_id).fetch_one(&mut *tx).await?
            } else {
                sqlx::query_scalar("UPDATE learning_records SET revision=revision+1 WHERE user_id=$1 AND id=$2 AND revision=$3 AND kind=$4 AND title=$5
 AND goal_id IS NOT DISTINCT FROM $6 AND project_id IS NOT DISTINCT FROM $7 RETURNING revision")
 .bind(owner).bind(entry.id).bind(entry.revision).bind(&entry.kind).bind(&entry.title).bind(entry.goal_id).bind(entry.project_id).fetch_one(&mut *tx).await?
            };
            let mut task = None::<Uuid>;
            let mut event = None::<Uuid>;
            if let Some(date) = entry.due {
                let title = format!("{} · {}", entry.stage, entry.title.trim());
                let id:Uuid=sqlx::query_scalar("INSERT INTO tasks(user_id,title,category,due_date,goal_id,project_id)
 SELECT $1,$2,kind,$3,goal_id,project_id FROM learning_records WHERE user_id=$1 AND id=$4 RETURNING id")
 .bind(owner).bind(&title).bind(date).bind(entry.id).fetch_one(&mut *tx).await?;
                task = Some(id);
                if let Some(time) = entry.time {
                    event=Some(sqlx::query_scalar("INSERT INTO calendar_events(user_id,title,event_date,start_time,all_day,category,task_id) VALUES($1,$2,$3,$4,false,'reminder',$5) RETURNING id")
 .bind(owner).bind(title).bind(date).bind(time).bind(id).fetch_one(&mut *tx).await?);
                }
            }
            sqlx::query("INSERT INTO learning_steps(user_id,record_id,revision,stage,note,recorded_on,task_id,event_id)
 SELECT $1,$2,$3,$4,$5,(now() AT TIME ZONE coalesce(e.timezone,p.timezone))::date,$6,$7 FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=$1 RETURNING revision")
.bind(owner).bind(entry.id).bind(rev).bind(entry.stage).bind(entry.note.trim()).bind(task).bind(event).fetch_one(&mut *tx).await?;
        }
        StudyChange::Start {
            course_id,
            id,
            title,
            subject,
            goal,
            minutes,
            date,
            until,
        } => {
            if title.trim().is_empty()
                || title.chars().count() > 200
                || subject.trim().is_empty()
                || subject.chars().count() > 60
                || !(1..=1440).contains(&minutes)
                || until.is_some_and(|d| d < date)
            {
                return Err(Error::RowNotFound);
            }
            sqlx::query("INSERT INTO tasks(user_id,id,title,category,goal_id,estimate_minutes,due_date,study_until,study_stage,course_id,project_id)
 SELECT $1,$2,$3,$4,coalesce($5,c.goal_id),$6,$7,$8,0,c.id,c.project_id
 FROM (SELECT 1) seed LEFT JOIN learning_records c ON c.user_id=$1 AND c.id=$9 AND c.kind='Course'
 WHERE ($9::uuid IS NULL OR c.id IS NOT NULL) AND ($5::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$5))
 ON CONFLICT DO NOTHING RETURNING id").bind(owner).bind(id).bind(title.trim()).bind(subject.trim()).bind(goal).bind(minutes).bind(date).bind(until).bind(course_id).fetch_one(&mut *tx).await?;
        }
        StudyChange::Finish { id } => {
            sqlx::query("UPDATE tasks SET study_closed=true,updated_at=now() WHERE user_id=$1 AND id=$2 AND completed AND study_stage IS NOT NULL AND NOT study_closed RETURNING id").bind(owner).bind(id).fetch_one(&mut *tx).await?;
        }
        StudyChange::Review { id, rating, due } => {
            let (Json(topic),today)=sqlx::query_as::<_,(Json<Topic>,chrono::NaiveDate)>("SELECT to_jsonb(t)||jsonb_build_object('minutes',0),
 (now() AT TIME ZONE coalesce(e.timezone,p.timezone))::date FROM tasks t JOIN user_preferences p USING(user_id)
 LEFT JOIN user_environment_prefs e USING(user_id)
 WHERE t.user_id=$1 AND t.id=$2 AND t.study_stage IS NOT NULL AND t.completed AND NOT t.study_closed FOR UPDATE OF t")
 .bind(owner).bind(id).fetch_one(&mut *tx).await?;
            let Some((stage, expected)) = topic.next(today, rating) else {
                return Err(Error::RowNotFound);
            };
            if due != expected {
                return Err(Error::RowNotFound);
            }
            sqlx::query("INSERT INTO tasks(user_id,title,category,project_id,goal_id,priority,estimate_minutes,due_date,study_until,study_stage,follows_task,recall,course_id)
 SELECT user_id,title,category,project_id,goal_id,priority,estimate_minutes,$3,study_until,$4,id,$5,course_id FROM tasks WHERE user_id=$1 AND id=$2
 ON CONFLICT DO NOTHING RETURNING id").bind(owner).bind(id).bind(due).bind(stage).bind(rating.key()).fetch_one(&mut *tx).await?;
            sqlx::query(
                "UPDATE tasks SET study_closed=true,updated_at=now() WHERE user_id=$1 AND id=$2",
            )
            .bind(owner)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await
}
