use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Options {
    pub adaptive: bool,
    pub alerts: bool,
    pub push: bool,
    pub quiet_start: i32,
    pub quiet_end: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Notice {
    pub id: Uuid,
    pub title: String,
    pub date: NaiveDate,
    pub read: bool,
    pub waiting: bool,
    pub active: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Review {
    pub period: String,
    pub starts_on: NaiveDate,
    pub ends_before: NaiveDate,
    pub completed_tasks: i64,
    pub focus_minutes: i64,
    pub milestones: Option<i64>,
    pub details: std::collections::BTreeMap<String, String>,
    pub reflection: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayPlan {
    pub options: Options,
    pub notices: Vec<Notice>,
    pub reviews: Vec<Review>,
    pub today: NaiveDate,
    pub brief: Vec<String>,
    pub today_free: Option<i64>,
    pub week_free: Option<i64>,
    pub workload: i64,
    pub unknown: i64,
    pub quiet: bool,
    pub outcomes: Vec<String>,
    pub targets: Vec<(String, i64, i64)>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanChange {
    Options(Options),
    Reset,
    Read(Uuid),
    Later(Uuid),
    Reflect {
        period: String,
        starts_on: NaiveDate,
        text: String,
    },
}
pub fn weight(positive: i64, negative: i64, snoozed: i64, done: i64) -> i64 {
    if positive + negative + snoozed < 3 {
        return 0;
    }
    (positive + 2 * done - 2 * negative - snoozed).clamp(-5, 5)
}
pub fn recent_weight([a, b, c, d, e, f, g, h]: [i64; 8]) -> i64 {
    let full = weight(a + e, b + f, c + g, d + h);
    if a + b + c < 3 {
        return full;
    }
    (full + weight(a, b, c, d)) / 2
}

#[test]
fn recent_feedback_needs_three_distinct_decisions() {
    assert_eq!(recent_weight([1, 0, 0, 1, 0, 0, 0, 0]), 0);
    assert_eq!(recent_weight([1, 0, 0, 0, 0, 3, 0, 0]), -5);
    assert_eq!(recent_weight([3, 0, 0, 0, 0, 3, 0, 0]), 0);
    assert_eq!(recent_weight([3, 0, 0, 3, 0, 3, 0, 0]), 4);
}
pub fn scenario(
    available: i64,
    committed: i64,
    days: i64,
    daily: i64,
    weekly_extra: i64,
    (sessions, minutes): (i64, i64),
    effort: i64,
) -> Option<(i64, i64)> {
    if !(1..=365).contains(&days)
        || !(0..=720).contains(&daily)
        || !(-5040..=5040).contains(&weekly_extra)
        || !(0..=7).contains(&sessions)
        || !(0..=720).contains(&minutes)
        || available < 0
        || committed < 0
        || effort < 0
    {
        return None;
    }
    let baseline = available.checked_mul(days)? / 7 - committed;
    let changed = baseline
        .checked_add(weekly_extra * days / 7)?
        .checked_sub(daily * days)?
        .checked_sub(((sessions * days + 6) / 7) * minutes)?
        .checked_sub(effort)?;
    Some((baseline, changed))
}
#[test]
fn bounded_feedback_and_scenario() {
    assert_eq!(scenario(700, 120, 3, 30, 0, (2, 20), 60), Some((180, 10)));
    assert_eq!(scenario(i64::MAX, 0, 7, 0, 0, (0, 0), 0), None);
    assert_eq!(scenario(0, 100, 7, 0, 0, (0, 0), i64::MAX), None);
    assert_eq!(scenario(0, -1, 7, 0, 0, (0, 0), 0), None);
    assert_eq!(weight(1, 1, 1, 1), 0);
    assert_eq!(weight(1, 1, 1, 0), -2);
    assert_eq!(weight(2, 0, 0, 2), 0);
    assert_eq!(weight(4, 0, 0, 2), 5);
    assert_eq!(weight(0, 9, 2, 0), -5);
    assert_eq!(
        scenario(900, 300, 14, 60, 120, (3, 20), 240),
        Some((1500, 540))
    );
    assert_eq!(scenario(900, 300, 0, 0, 0, (0, 0), 0), None);
}
