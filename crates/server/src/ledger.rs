use chrono::NaiveDate;
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;
use yearcraft_shared::{ImportRequest, LedgerRow};

fn parse(text: &str, currency: &str) -> Result<Vec<LedgerRow>, String> {
    if text.len() > 262144 {
        return Err("Use a CSV smaller than 256 KiB.".into());
    }
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headers = reader.headers().map_err(|_| "Cannot read the header.")?;
    if !headers.iter().eq([
        "date",
        "type",
        "category",
        "amount",
        "currency",
        "description",
    ]) {
        return Err("Use the six column headings from the YearCraft export.".into());
    }
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (i, record) in reader.records().enumerate() {
        if i >= 500 {
            return Err("Import up to 500 rows at once.".into());
        }
        let invalid = || {
            format!("Check record {}. Use YYYY-MM-DD, income or expense, a category and a positive amount with at most two decimal places.",i+1)
        };
        let r = record.map_err(|_| invalid())?;
        let date = r[0].parse::<NaiveDate>().map_err(|_| invalid())?;
        let income = match &r[1] {
            "income" => true,
            "expense" => false,
            _ => return Err(invalid()),
        };
        let category = r[2].trim();
        let amount = Decimal::from_str_exact(r[3].trim()).map_err(|_| invalid())?;
        if &r[4] != currency {
            return Err(format!(
                "Record {} must use {currency}. No conversion is performed.",
                i + 1
            ));
        }
        if !((1..=80).contains(&category.chars().count())
            && amount > Decimal::ZERO
            && amount.normalize().scale() <= 2
            && amount < Decimal::from(1_000_000_000_000_i64))
            || r[5].chars().count() > 1000
            || r.iter().any(|s| s.contains('\0'))
            || date.to_string() != r[0]
            || r[0].len() != 10
        {
            return Err(invalid());
        }
        let description = r[5].to_owned();
        let duplicate = !seen.insert((
            date,
            income,
            category.to_lowercase(),
            amount,
            description.clone(),
        ));
        rows.push(LedgerRow {
            date,
            income,
            category: category.into(),
            amount,
            description,
            duplicate,
        });
    }
    if rows.is_empty() {
        return Err("Include at least one transaction.".into());
    }
    Ok(rows)
}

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
