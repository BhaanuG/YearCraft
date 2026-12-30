use sqlx::{Error, PgPool};
use uuid::Uuid;
use yearcraft_shared::{
    intelligence::{Recommendation, RecommendationAction},
    validation::validate_title,
};

pub async fn apply(
    pool: &PgPool,
    user: Uuid,
    id: Uuid,
    status: &str,
    title: Option<&str>,
) -> Result<(), Error> {
    let mut tx = pool.begin().await?;
    // Acquire locks in publication order. The task insert also invalidates scheduling.
    let dirty = sqlx::query_scalar::<_, Vec<String>>(
        "SELECT dirty FROM intelligence_jobs WHERE user_id=$1 AND daily_at>now() FOR UPDATE",
    )
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    let (record, previous, category, executed) =
        sqlx::query_as::<_, (sqlx::types::Json<Recommendation>, String, String, bool)>(
            "SELECT payload,status,category,executed_at IS NOT NULL FROM insights
         WHERE user_id=$1 AND id=$2 AND current_version AND valid_until>now()
         AND (status<>'snoozed' OR snooze_until<=now()) FOR UPDATE",
        )
        .bind(user)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if dirty.iter().any(|a| a == "all" || a == &category) {
        return Err(Error::RowNotFound);
    }
    if executed && status == "accepted" {
        return Ok(());
    }
    if !matches!(previous.as_str(), "new" | "active" | "viewed" | "snoozed") {
        return Err(Error::RowNotFound);
    }
    let mut outcome = status;
    let mut task = None;
    match status {
        "accepted" => {
            let RecommendationAction::CreateTask {
                title: original,
                due_date,
            } = record.0.action
            else {
                return Err(Error::RowNotFound);
            };
            let name =
                validate_title(title.unwrap_or(&original), 280).map_err(|_| Error::RowNotFound)?;
            if name != original {
                outcome = "modified"
            }
            task = Some(
                sqlx::query_scalar::<_, Uuid>(
                    "INSERT INTO tasks(user_id,title,due_date) VALUES($1,$2,$3) RETURNING id",
                )
                .bind(user)
                .bind(name)
                .bind(due_date)
                .fetch_one(&mut *tx)
                .await?,
            );
        }
        "dismissed" | "snoozed" | "viewed" => {}
        _ => return Err(Error::RowNotFound),
    }
    sqlx::query("UPDATE insights SET status=$3,task_id=$4,executed_at=CASE WHEN $4::uuid IS NOT NULL THEN now() END,
        snooze_until=CASE WHEN $3='snoozed' THEN now()+interval '24 hours' END
        WHERE user_id=$1 AND id=$2")
        .bind(user).bind(id).bind(outcome).bind(task).execute(&mut *tx).await?;
    tx.commit().await
}
