use chrono::NaiveDate;
use rust_decimal::Decimal;

use std::collections::HashSet;

use crate::LedgerRow;

pub fn parse(text: &str, currency: &str) -> Result<Vec<LedgerRow>, String> {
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
