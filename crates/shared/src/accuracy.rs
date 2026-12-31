use rust_decimal::{Decimal as D, MathematicalOps};

#[derive(Debug, PartialEq)]
pub struct Score {
    pub scored: usize,
    pub skipped: usize,
    pub mae: D,
    pub rmse: D,
    pub bias: D,
}

/// Each callback sees only earlier outcomes and the next observation date.
pub type Point = (chrono::NaiveDate, Option<D>);
pub fn replay(
    rows: &[Point],
    max_age: i64,
    forecast: impl Fn(&[Point], chrono::NaiveDate) -> Option<D>,
) -> Option<Score> {
    if rows.windows(2).any(|w| w[0].0 >= w[1].0) {
        return None;
    }
    let (mut total, mut absolute, mut squares, mut scored) = (D::ZERO, D::ZERO, D::ZERO, 0usize);
    for (i, &(day, actual)) in rows.iter().enumerate() {
        let Some(value) = actual else { continue };
        let prior = &rows[..i];
        let Some(last) = prior.iter().rev().find(|r| r.1.is_some()) else {
            continue;
        };
        if (day - last.0).num_days() > max_age {
            continue;
        }
        let Some(predicted) = forecast(prior, day) else {
            continue;
        };
        let error = predicted.checked_sub(value)?;
        total = total.checked_add(error)?;
        absolute = absolute.checked_add(error.abs())?;
        squares = squares.checked_add(error.checked_mul(error)?)?;
        scored += 1;
    }
    if scored < 3 {
        return None;
    }
    let n = D::from(scored);
    Some(Score {
        scored,
        skipped: rows.len() - scored,
        mae: absolute / n,
        rmse: (squares / n).sqrt()?,
        bias: total / n,
    })
}

fn median3(rows: &[Point]) -> Option<D> {
    let n = rows.len();
    if n < 3 {
        return None;
    }
    let mut v = [rows[n - 3].1?, rows[n - 2].1?, rows[n - 1].1?];
    v.sort();
    Some(v[1])
}

pub struct Outlook {
    pub central: D,
    pub median_won: bool,
    pub median: Score,
    pub last: Score,
}

/// Require six adjacent, closed, observed calendar months. Compare identical folds.
pub fn monthly(rows: &[Point], today: chrono::NaiveDate) -> Option<Outlook> {
    use chrono::{Datelike, Months};
    let first = today.with_day(1)?;
    if rows.len() != 6
        || rows.iter().enumerate().any(|(i, r)| {
            r.1.is_none() || first.checked_sub_months(Months::new(6 - i as u32)) != Some(r.0)
        })
    {
        return None;
    }
    let median = replay(rows, 31, |past, _| median3(past))?;
    let last = replay(rows, 31, |past, _| {
        if past.len() >= 3 {
            past.last()?.1
        } else {
            None
        }
    })?;
    let median_won = median.mae < last.mae && median.rmse <= last.rmse;
    Some(Outlook {
        central: if median_won {
            median3(rows)?
        } else {
            rows.last()?.1?
        },
        median_won,
        median,
        last,
    })
}
