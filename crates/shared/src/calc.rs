//! Pure, deterministic calculations used across server and WASM frontend.

use crate::{FinanceSummary, FinancialTransaction, MoodLevel, YearDot};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashSet};

/// Compute exact decimal income, expense, and net totals.
pub fn compute_finance_summary(transactions: &[FinancialTransaction]) -> FinanceSummary {
    let mut total_income = Decimal::ZERO;
    let mut total_expenses = Decimal::ZERO;

    for tx in transactions {
        if tx.is_income {
            total_income += tx.amount;
        } else {
            total_expenses += tx.amount;
        }
    }

    FinanceSummary {
        total_income,
        total_expenses,
        net_balance: total_income - total_expenses,
    }
}

/// Compute savings jar fill percentage clamped to [0, 100] using Decimal math.
pub fn savings_fill_percent(current: Decimal, target: Decimal) -> Decimal {
    if target <= Decimal::ZERO || current <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    let pct = (current / target) * Decimal::from(100);
    if pct > Decimal::from(100) {
        Decimal::from(100)
    } else {
        pct.round_dp(2)
    }
}

/// Compute overall goal progress percentage (0..=100) from individual goal progresses.
pub fn overall_goal_progress(progresses: &[i16]) -> u8 {
    if progresses.is_empty() {
        return 0;
    }
    let sum: i64 = progresses
        .iter()
        .map(|p| i64::from((*p).clamp(0, 100)))
        .sum();
    let avg = sum / (progresses.len() as i64);
    avg.clamp(0, 100) as u8
}

/// Compute consecutive-day habit streak ending on `today` (or `today - 1` if today isn't logged yet).
pub fn calculate_streak(completed_dates: &[NaiveDate], today: NaiveDate) -> u32 {
    if completed_dates.is_empty() {
        return 0;
    }
    let date_set: HashSet<NaiveDate> = completed_dates.iter().copied().collect();
    let mut cursor = if date_set.contains(&today) {
        today
    } else if let Some(yesterday) = today.pred_opt() {
        if date_set.contains(&yesterday) {
            yesterday
        } else {
            return 0;
        }
    } else {
        return 0;
    };

    let mut streak = 0u32;
    while date_set.contains(&cursor) {
        streak += 1;
        match cursor.pred_opt() {
            Some(prev) => cursor = prev,
            None => break,
        }
    }
    streak
}

/// Check if a year is a Gregorian leap year.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Generate all 365 (or 366 for leap years) dots for a given year.
pub fn build_year_dots(year: i32, moods: &BTreeMap<NaiveDate, MoodLevel>) -> Vec<YearDot> {
    let total_days = if is_leap_year(year) { 366 } else { 365 };
    let mut dots = Vec::with_capacity(total_days);
    let mut date = NaiveDate::from_ymd_opt(year, 1, 1).expect("valid start date");
    while date.year() == year {
        dots.push(YearDot {
            date,
            mood: moods.get(&date).copied(),
        });
        match date.succ_opt() {
            Some(next) => date = next,
            None => break,
        }
    }
    dots
}

/// Compute mood distribution counts across a slice of dots.
pub fn mood_distribution(dots: &[YearDot]) -> BTreeMap<MoodLevel, usize> {
    let mut counts = BTreeMap::new();
    for level in MoodLevel::ALL {
        counts.insert(level, 0usize);
    }
    for dot in dots {
        if let Some(m) = dot.mood {
            *counts.entry(m).or_insert(0) += 1;
        }
    }
    counts
}

/// Returns the number of days in a given (year, month 1..=12).
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn d(s: &str) -> Decimal {
        Decimal::from_str_exact(s).unwrap()
    }

    #[test]
    fn exact_decimal_finance_summary() {
        let uid = Uuid::new_v4();
        let date = NaiveDate::from_ymd_opt(2027, 1, 15).unwrap();
        let txs = vec![
            FinancialTransaction {
                id: Uuid::new_v4(),
                user_id: uid,
                amount: d("1000.10"),
                category: "Salary".into(),
                is_income: true,
                description: None,
                occurred_on: date,
            },
            FinancialTransaction {
                id: Uuid::new_v4(),
                user_id: uid,
                amount: d("0.20"),
                category: "Coffee".into(),
                is_income: false,
                description: None,
                occurred_on: date,
            },
        ];
        let summary = compute_finance_summary(&txs);
        assert_eq!(summary.total_income, d("1000.10"));
        assert_eq!(summary.total_expenses, d("0.20"));
        assert_eq!(summary.net_balance, d("999.90"));
    }

    #[test]
    fn savings_fill_percentage_clamps_properly() {
        assert_eq!(savings_fill_percent(d("250"), d("1000")), d("25"));
        assert_eq!(savings_fill_percent(d("1500"), d("1000")), d("100"));
        assert_eq!(savings_fill_percent(d("0"), d("1000")), d("0"));
        assert_eq!(savings_fill_percent(d("100"), d("0")), d("0"));
    }

    #[test]
    fn streak_handles_today_and_yesterday() {
        let today = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
        let dates = vec![
            NaiveDate::from_ymd_opt(2027, 1, 7).unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 8).unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 9).unwrap(),
        ];
        assert_eq!(calculate_streak(&dates, today), 3);

        let mut with_today = dates;
        with_today.push(today);
        assert_eq!(calculate_streak(&with_today, today), 4);
    }

    #[test]
    fn leap_year_dots_count() {
        let map = BTreeMap::new();
        assert_eq!(build_year_dots(2027, &map).len(), 365);
        assert_eq!(build_year_dots(2028, &map).len(), 366);
        assert_eq!(days_in_month(2027, 2), 28);
        assert_eq!(days_in_month(2028, 2), 29);
    }
}
