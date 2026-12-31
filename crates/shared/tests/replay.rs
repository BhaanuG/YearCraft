//! Rolling-origin replay. Predict from earlier records only.
use chrono::NaiveDate;
use rust_decimal::Decimal as D;
use uuid::Uuid;
use yearcraft_shared::{cash::*, intelligence::*, planning, study::*, HabitItem};
type Point = (NaiveDate, Option<D>);
#[derive(Debug, PartialEq)]
struct Score {
    scored: usize,
    skipped: usize,
    mae: D,
    bias: D,
}
fn replay(
    rows: &[Point],
    max_age: i64,
    forecast: impl Fn(&[Point], NaiveDate) -> Option<D>,
) -> Option<Score> {
    if rows.windows(2).any(|w| w[0].0 >= w[1].0) {
        return None;
    }
    let (mut total, mut absolute, mut scored) = (D::ZERO, D::ZERO, 0usize);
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
        scored += 1;
    }
    if scored < 3 {
        return None;
    }
    Some(Score {
        scored,
        skipped: rows.len() - scored,
        mae: absolute / D::from(scored),
        bias: total / D::from(scored),
    })
}
fn date(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2028, m, d).unwrap()
}
#[test]
fn monthly_savings_without_future_leakage() {
    let mut rows: Vec<Point> = [
        (1, 31, 32000),
        (2, 29, 41000),
        (3, 31, 53000),
        (4, 30, 63000),
        (7, 31, 70000),
    ]
    .into_iter()
    .map(|(m, d, v)| (date(m, d), Some(D::from(v))))
    .collect();
    let predict = |past: &[Point], _| {
        Some(
            simulate_savings(&SavingsSimulationInput {
                target_amount: D::from(80000),
                current_saved: past.last()?.1?,
                monthly_contribution: D::from(10000),
                months_remaining: 1,
            })
            .projected_total,
        )
    };
    // Predicted 42000, 51000, 63000. July lacks a fresh baseline.
    let score = replay(&rows, 31, predict).unwrap();
    assert_eq!(
        (
            score.scored,
            score.skipped,
            score.mae,
            score.bias.round_dp(2)
        ),
        (3, 2, D::from(1000), D::new(-33333, 2))
    );
    rows[2].1 = None;
    assert!(replay(&rows, 31, predict).is_none());
    rows[2].0 = rows[1].0;
    assert!(replay(&rows, 31, predict).is_none());
}
#[test]
fn cash_pressure_before_payday() {
    let mut book = CashBook {
        tracked_net: D::from(500),
        today: date(2, 1),
        debts: vec![],
        recent: vec![],
        budgets: vec![],
        goals: vec![],
        rules: vec![],
        accounts: vec![Account {
            id: Uuid::nil(),
            name: "Wallet".into(),
            balance: D::from(500),
            reserve: D::from(100),
        }],
    };
    for (kind, amount, due) in [
        ("bill", 350, date(2, 3)),
        ("subscription", 80, date(2, 29)),
        ("income", 200, date(3, 1)),
        ("bill", 800, date(3, 2)),
    ] {
        book.rules.push(Rule {
            id: Uuid::nil(),
            name: kind.into(),
            kind: kind.into(),
            amount: D::from(amount),
            due,
            monthly: false,
        });
    }
    let f = book.forecast(D::ZERO);
    assert_eq!(
        (f.low, f.end, f.pressure),
        (D::from(-30), D::from(170), Some(date(2, 29)))
    );
}
#[test]
fn dated_learning_and_feedback() {
    let mut topic = Topic {
        course_id: None,
        id: Uuid::nil(),
        title: "Rust".into(),
        category: String::new(),
        study_stage: 0,
        study_until: Some(date(3, 4)),
        completed: true,
        due_date: None,
        estimate_minutes: Some(30),
        goal_id: None,
        minutes: 0,
    };
    for (day, rating, expected) in [
        (date(2, 26), Recall::Remembered, (1, date(2, 29))),
        (date(2, 29), Recall::Again, (0, date(3, 1))),
        (date(3, 1), Recall::Remembered, (1, date(3, 4))),
    ] {
        assert_eq!(topic.next(day, rating), Some(expected));
        topic.study_stage = expected.0;
    }
    assert!(topic.next(date(3, 4), Recall::Again).is_none());
    topic.study_stage = -2;
    assert!(topic.next(date(2, 29), Recall::Remembered).is_none());
    // 600 available, 150 committed, 140 study, two 30 minute routines and 300 goal minutes.
    assert_eq!(
        planning::scenario(600, 150, 7, 20, 0, (2, 30), 300),
        Some((450, -50))
    );
    assert_eq!(
        [
            planning::weight(2, 0, 0, 0),
            planning::weight(2, 1, 0, 0),
            planning::weight(2, 1, 0, 1)
        ],
        [0, 0, 2]
    );
}
#[test]
fn checkins_and_sleep_thresholds() {
    let mut h = HabitItem {
        prompt_at: None,
        quantity_target: None,
        unit: None,
        quantity: None,
        recorded_target: None,
        recorded_unit: None,
        routine: String::new(),
        weekdays: "1234567".into(),
        scheduled_today: true,
        skipped_today: false,
        recent_skips: 0,
        recent_done: 0,
        id: Uuid::nil(),
        user_id: Uuid::nil(),
        name: "Read".into(),
        icon: String::new(),
        color: String::new(),
        target_per_week: 2,
        active: true,
        sort_order: 0,
        current_streak: 0,
        completed_today: false,
        week_dots: vec![true, false],
    };
    assert!(h.needs_checkin());
    h.skipped_today = true;
    assert!(!h.needs_checkin());
    h.skipped_today = false;
    h.week_dots.push(true);
    assert!(!h.needs_checkin());
    let prefs = IntelligencePreferences {
        wellness_enabled: true,
        ..Default::default()
    };
    for (count, avg, expected) in [
        (4, 6, false),
        (5, 6, true),
        (6, 7, false),
        (5, -1, false),
        (15, 6, false),
    ] {
        let recs = generate_recommendations(&IntelligenceInput {
            today: date(2, 29),
            currency: "INR",
            prefs: &prefs,
            overdue: &[],
            habits: &[],
            goals: &[],
            savings: &[],
            previous_surplus: None,
            sleep_sample_count: count,
            avg_sleep_hours: Some(D::from(avg)),
        });
        assert_eq!(
            recs.iter().any(|r| r.category == InsightCategory::Wellness),
            expected
        );
    }
}
