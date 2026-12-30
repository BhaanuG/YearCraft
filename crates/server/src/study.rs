use sqlx::{types::Json, Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::study::{StudyChange, StudyQueue, Topic};

pub async fn queue(pool: &PgPool, owner: Uuid) -> Result<StudyQueue, Error> {
    let today = crate::cash::day(pool, owner).await?;
    let topics=sqlx::query_scalar::<_,Json<Topic>>("SELECT to_jsonb(t)||jsonb_build_object('minutes',(
 SELECT coalesce(sum(f.actual_minutes),0) FROM focus_sessions f WHERE f.user_id=$1 AND f.task_id=t.id
 AND f.ended_at BETWEEN f.started_at AND now() AND f.actual_minutes>0 AND f.mode<>'break'))
 FROM tasks t WHERE user_id=$1 AND study_stage IS NOT NULL AND NOT study_closed ORDER BY due_date,title")
 .bind(owner).fetch_all(pool).await?.into_iter().map(|row|row.0).collect();
    Ok(StudyQueue { today, topics })
}

pub async fn change(pool: &PgPool, owner: Uuid, input: StudyChange) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    match input {
        StudyChange::Start {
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
            sqlx::query("INSERT INTO tasks(user_id,id,title,category,goal_id,estimate_minutes,due_date,study_until,study_stage)
 SELECT $1,$2,$3,$4,$5,$6,$7,$8,0 WHERE $5::uuid IS NULL OR EXISTS(SELECT FROM goals WHERE user_id=$1 AND id=$5)
 ON CONFLICT DO NOTHING RETURNING id").bind(owner).bind(id).bind(title.trim()).bind(subject.trim()).bind(goal).bind(minutes).bind(date).bind(until).fetch_one(&mut *tx).await?;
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
            sqlx::query("INSERT INTO tasks(user_id,title,category,project_id,goal_id,priority,estimate_minutes,due_date,study_until,study_stage,follows_task,recall)
 SELECT user_id,title,category,project_id,goal_id,priority,estimate_minutes,$3,study_until,$4,id,$5 FROM tasks WHERE user_id=$1 AND id=$2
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
