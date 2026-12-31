use rust_decimal::{Decimal as D, MathematicalOps};

/// Documented evidence-quality tiers based strictly on out-of-sample observation count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceQuality {
    /// Fewer than 3 valid scored observations.
    InsufficientData,
    /// Between 3 and 5 valid scored observations.
    LimitedEvidence,
    /// 6 or more valid scored observations.
    EstablishedPattern,
}

impl EvidenceQuality {
    pub fn from_samples(scored: usize) -> Self {
        match scored {
            0..=2 => Self::InsufficientData,
            3..=5 => Self::LimitedEvidence,
            _ => Self::EstablishedPattern,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::InsufficientData => "Insufficient data",
            Self::LimitedEvidence => "Limited evidence",
            Self::EstablishedPattern => "Established pattern",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::InsufficientData => {
                "Fewer than 3 valid historical observations; no reliable trend or range is shown."
            }
            Self::LimitedEvidence => {
                "Based on 3–5 observations; treat estimates as provisional and subject to revision."
            }
            Self::EstablishedPattern => {
                "Based on 6+ observations; still conditional on past patterns continuing."
            }
        }
    }
}

/// Exact Decimal empirical scenario band derived strictly from prior replay residuals.
/// Never represents a parametric confidence interval or guaranteed outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioBand {
    pub conservative: D,
    pub expected: D,
    pub optimistic: D,
    pub evidence: EvidenceQuality,
}

#[derive(Debug, PartialEq)]
pub struct Score {
    pub scored: usize,
    pub skipped: usize,
    pub mae: D,
    pub rmse: D,
    pub bias: D,
    pub evidence: EvidenceQuality,
}

/// Retain a simpler baseline whenever an adaptive forecast fails to strictly lower MAE
/// or increases RMSE on identical chronological folds.
pub fn adaptive_beats_baseline(adaptive: &Score, baseline: &Score) -> bool {
    adaptive.scored == baseline.scored
        && adaptive.scored >= 3
        && adaptive.mae < baseline.mae
        && adaptive.rmse <= baseline.rmse
}

/// Compute exact empirical coverage percentage for `(lower, upper, actual)` tuples.
/// Returns `None` when empty so missing data is never reported as 0%.
pub fn interval_coverage(intervals: &[(D, D, D)]) -> Option<D> {
    if intervals.is_empty() {
        return None;
    }
    let covered = intervals
        .iter()
        .filter(|&&(lo, hi, actual)| lo <= hi && actual >= lo && actual <= hi)
        .count();
    Some((D::from(covered) * D::from(100)) / D::from(intervals.len()))
}

/// Build conservative / expected / optimistic scenarios from prior out-of-sample residuals
/// (`actual - predicted`). Requires at least 3 residuals and never fabricates bounds.
pub fn scenario_band(central: D, residuals: &[D]) -> Option<ScenarioBand> {
    if residuals.len() < 3 {
        return None;
    }
    let min_r = *residuals.iter().min()?;
    let max_r = *residuals.iter().max()?;
    Some(ScenarioBand {
        conservative: central.checked_add(min_r)?,
        expected: central,
        optimistic: central.checked_add(max_r)?,
        evidence: EvidenceQuality::from_samples(residuals.len()),
    })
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
        evidence: EvidenceQuality::from_samples(scored),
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
    pub evidence: EvidenceQuality,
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
    let median_won = adaptive_beats_baseline(&median, &last);
    Some(Outlook {
        central: if median_won {
            median3(rows)?
        } else {
            rows.last()?.1?
        },
        median_won,
        evidence: EvidenceQuality::from_samples(median.scored),
        median,
        last,
    })
}
