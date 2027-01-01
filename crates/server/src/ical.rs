pub use yearcraft_shared::ical::export;
pub async fn save(
    pool: &sqlx::PgPool,
    owner: uuid::Uuid,
    mut events: Vec<yearcraft_shared::calendar_import::Event>,
) -> Result<u64, sqlx::Error> {
    events.sort_by(|a, b| a.uid.cmp(&b.uid));
    let mut tx = pool.begin().await?;
    let mut count = 0;
    for e in events {
        let original = e
            .uid
            .strip_suffix("@yearcraft")
            .and_then(|s| s.parse::<uuid::Uuid>().ok());
        count+=sqlx::query("INSERT INTO calendar_events(user_id,import_uid,title,description,category,event_date,start_time,end_time,all_day)
 SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9 WHERE NOT EXISTS(SELECT FROM calendar_events WHERE user_id=$1 AND id=$10)
 ON CONFLICT (user_id,import_uid) WHERE import_uid IS NOT NULL DO NOTHING")
 .bind(owner).bind(e.uid).bind(e.title).bind(e.description).bind(e.category).bind(e.date).bind(e.times.map(|t|t.0)).bind(e.times.and_then(|t|t.1)).bind(e.times.is_none()).bind(original).execute(&mut *tx).await?.rows_affected();
    }
    tx.commit().await?;
    Ok(count)
}
