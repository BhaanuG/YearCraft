use chrono::NaiveDate;
use rust_decimal::{Decimal as D, MathematicalOps};

/// Documented evidence-quality tiers. Sample count alone never grants `EstablishedPattern`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceQuality {
    /// Fewer than 3 valid scored observations, or missing/stale critical evidence.
    InsufficientData,
    /// 3+ observations, or 6+ observations lacking completeness, recency, or stable error.
    LimitedEvidence,
    /// 6+ valid observations with high completeness, recent data, and bounded relative error.
    EstablishedPattern,
}

impl EvidenceQuality {
    /// Conservative count-only classification: sample count alone never certifies reliability.
    pub fn from_samples(scored: usize) -> Self {
        if scored < 3 {
            Self::InsufficientData
        } else {
            Self::LimitedEvidence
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
                "Fewer than 3 valid observations or stale/incomplete records; no reliable pattern is claimed."
            }
            Self::LimitedEvidence => {
                "Provisional evidence only — sample size, completeness, recency, or variability does not yet establish a stable pattern."
            }
            Self::EstablishedPattern => {
                "6+ recent, complete observations with bounded error; still conditional on past patterns continuing."
            }
        }
    }
}

/// Multi-factor criteria for honest evidence-quality assessment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvidenceInput {
    pub scored: usize,
    pub total_expected: usize,
    pub days_since_last: i64,
    pub max_age_days: i64,
    pub mae: D,
    pub scale: D,
    pub beats_or_matches_baseline: bool,
}

/// Assess evidence quality from sample size, completeness, recency, relative error, and baseline comparison.
pub fn assess_evidence(input: &EvidenceInput) -> EvidenceQuality {
    if input.scored < 3 || input.days_since_last > input.max_age_days {
        return EvidenceQuality::InsufficientData;
    }
    if input.scored < 6 || input.total_expected == 0 {
        return EvidenceQuality::LimitedEvidence;
    }
    let completeness_ok = input.scored * 5 >= input.total_expected * 4; // >= 80%
    let error_ok = if input.scale > D::ZERO {
        match input.mae.checked_mul(D::from(100)) {
            Some(num) => num
                .checked_div(input.scale)
                .is_some_and(|r| r <= D::from(35)),
            None => false,
        }
    } else {
        input.mae == D::ZERO
    };
    if completeness_ok && error_ok && input.beats_or_matches_baseline {
        EvidenceQuality::EstablishedPattern
    } else {
        EvidenceQuality::LimitedEvidence
    }
}

/// Whether higher or lower values represent a more desirable outcome for a metric.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeDirection {
    /// Higher is better (e.g. savings, net cash flow, income).
    HigherIsBetter,
    /// Lower is better (e.g. expenses, debt, task duration overrun).
    LowerIsBetter,
}

/// Exact Decimal empirical scenario band derived strictly from prior replay residuals.
/// Values are guaranteed ordered relative to `OutcomeDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioBand {
    pub conservative: D,
    pub expected: D,
    pub optimistic: D,
    pub direction: OutcomeDirection,
    pub evidence: EvidenceQuality,
}

/// Objective breakdown of prediction interval checks separating invalid bounds from forecast misses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntervalStats {
    pub total: usize,
    pub covered: usize,
    pub misses: usize,
    pub invalid: usize,
    pub coverage_pct: Option<D>,
}

#[derive(Debug, PartialEq)]
pub struct Score {
    pub scored: usize,
    pub skipped: usize,
    pub mae: D,
    pub rmse: D,
    pub bias: D,
    pub evidence: EvidenceQuality,
    /// Exact observation dates scored in chronological order (prevents mismatched fold comparisons).
    pub fold_dates: Vec<NaiveDate>,
}

/// Retain a simpler baseline whenever an adaptive forecast fails to evaluate the exact same
/// chronological folds (`fold_dates`), lacks 3+ observations, fails to strictly lower MAE,
/// or increases RMSE.
pub fn adaptive_beats_baseline(adaptive: &Score, baseline: &Score) -> bool {
    adaptive.scored >= 3
        && adaptive.scored == baseline.scored
        && !adaptive.fold_dates.is_empty()
        && adaptive.fold_dates == baseline.fold_dates
        && adaptive.mae < baseline.mae
        && adaptive.rmse <= baseline.rmse
}

/// Evaluate `(lower, upper, actual)` prediction intervals while explicitly separating
/// malformed bounds (`lower > upper`) from legitimate forecast misses.
pub fn interval_coverage(intervals: &[(D, D, D)]) -> Option<IntervalStats> {
    if intervals.is_empty() {
        return None;
    }
    let (mut covered, mut misses, mut invalid) = (0usize, 0usize, 0usize);
    for &(lo, hi, actual) in intervals {
        if lo > hi {
            invalid += 1;
        } else if actual >= lo && actual <= hi {
            covered += 1;
        } else {
            misses += 1;
        }
    }
    let valid = covered + misses;
    let coverage_pct = if valid > 0 {
        D::from(covered)
            .checked_mul(D::from(100))
            .and_then(|n| n.checked_div(D::from(valid)))
    } else {
        None
    };
    Some(IntervalStats {
        total: intervals.len(),
        covered,
        misses,
        invalid,
        coverage_pct,
    })
}

/// Build conservative / expected / optimistic scenarios from prior out-of-sample residuals
/// (`actual - predicted`). Guarantees:
/// - `HigherIsBetter`: `conservative <= expected <= optimistic`
/// - `LowerIsBetter`:  `conservative >= expected >= optimistic`
pub fn scenario_band(
    central: D,
    residuals: &[D],
    direction: OutcomeDirection,
) -> Option<ScenarioBand> {
    if residuals.len() < 3 {
        return None;
    }
    let min_r = (*residuals.iter().min()?).min(D::ZERO);
    let max_r = (*residuals.iter().max()?).max(D::ZERO);
    let low = central.checked_add(min_r)?;
    let high = central.checked_add(max_r)?;
    let (conservative, optimistic) = match direction {
        OutcomeDirection::HigherIsBetter => (low, high),
        OutcomeDirection::LowerIsBetter => (high, low),
    };
    Some(ScenarioBand {
        conservative,
        expected: central,
        optimistic,
        direction,
        evidence: EvidenceQuality::from_samples(residuals.len()),
    })
}

/// Each callback sees only earlier outcomes and the next observation date.
pub type Point = (NaiveDate, Option<D>);
pub fn replay(
    rows: &[Point],
    max_age: i64,
    forecast: impl Fn(&[Point], NaiveDate) -> Option<D>,
) -> Option<Score> {
    if rows.windows(2).any(|w| w[0].0 >= w[1].0) {
        return None;
    }
    let (mut total, mut absolute, mut squares, mut scored) = (D::ZERO, D::ZERO, D::ZERO, 0usize);
    let mut fold_dates = Vec::new();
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
        fold_dates.push(day);
    }
    if scored < 3 {
        return None;
    }
    let n = D::from(scored);
    Some(Score {
        scored,
        skipped: rows.len() - scored,
        mae: absolute.checked_div(n)?,
        rmse: squares.checked_div(n)?.sqrt()?,
        bias: total.checked_div(n)?,
        evidence: EvidenceQuality::from_samples(scored),
        fold_dates,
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
    compare(rows, 31)
}

/// Six complete trailing weeks. Empty weeks cannot distinguish inactivity from missing logs.
pub fn weekly_pace(rows: &[Point], today: chrono::NaiveDate) -> Option<Outlook> {
    if rows.len() != 6
        || rows.iter().enumerate().any(|(i, (date, value))| {
            (today - *date).num_days() != 7 * (6 - i as i64)
                || value.is_none_or(|v| v <= D::ZERO || !v.fract().is_zero())
        })
    {
        return None;
    }
    compare(rows, 7)
}

fn compare(rows: &[Point], gap: i64) -> Option<Outlook> {
    let median = replay(rows, gap, |past, _| median3(past))?;
    let last = replay(rows, gap, |past, _| {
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
