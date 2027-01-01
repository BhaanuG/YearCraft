use sqlx::PgPool;
use uuid::Uuid;
use yearcraft_shared::{ledger::parse, ImportRequest, LedgerRow};

pub async fn process(
    pool: &PgPool,
    owner: Uuid,
    request: ImportRequest,
) -> Result<Vec<LedgerRow>, String> {
    let failed =
        |_: sqlx::Error| "Import unavailable. Check your ledger before retrying.".to_owned();
    let mut tx = pool.begin().await.map_err(failed)?;
    let currency = sqlx::query_scalar::<_, String>(
        "SELECT currency FROM user_preferences WHERE user_id=$1 FOR UPDATE",
    )
    .bind(owner)
    .fetch_one(&mut *tx)
    .await
    .map_err(failed)?;
    let mut rows = parse(&request.csv, &currency)?;
    let duplicates=sqlx::query_scalar::<_,i64>("SELECT DISTINCT r.n FROM jsonb_array_elements($2) WITH ORDINALITY AS r(item,n)
 JOIN transactions t ON t.user_id=$1 AND t.occurred_on=(r.item->>'date')::date AND t.amount=(r.item->>'amount')::numeric
 AND t.is_income=(r.item->>'income')::boolean AND lower(t.category)=lower(r.item->>'category')
 AND coalesce(t.description,'')=r.item->>'description'")
 .bind(owner).bind(sqlx::types::Json(&rows)).fetch_all(&mut *tx).await.map_err(failed)?;
    for n in duplicates {
        rows[n as usize - 1].duplicate = true;
    }
    if let Some(approved) = request.approved {
        if approved != rows {
            return Err("The preview changed. Review the CSV again.".into());
        }
        sqlx::query("INSERT INTO transactions(user_id,occurred_on,is_income,category,amount,description)
 SELECT $1,r.date,r.income,r.category,r.amount,nullif(r.description,'') FROM jsonb_to_recordset($2)
 AS r(date date,income boolean,category text,amount numeric,description text,duplicate boolean) WHERE NOT r.duplicate")
 .bind(owner).bind(sqlx::types::Json(&rows)).execute(&mut *tx).await.map_err(failed)?;
    }
    tx.commit().await.map_err(failed)?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    #[test]
    fn quoted_fields_and_exact_duplicate_detection() {
        let header = "date,type,category,amount,currency,description\n";
        let row = "2028-02-29,expense,Food,10.05,INR,\"rice, beans\"\n";
        let rows = parse(&format!("{header}{row}{row}"), "INR").unwrap();
        assert_eq!(rows[0].amount, Decimal::new(1005, 2));
        assert_eq!(rows[0].description, "rice, beans");
        assert!(!rows[0].duplicate && rows[1].duplicate);
        for bad in ["0", "-1", "10.055", "NaN"] {
            assert!(parse(&format!("{header}{row}").replace("10.05", bad), "INR").is_err())
        }
        assert!(parse(&format!("{header}{row}"), "USD").is_err());
    }
}
