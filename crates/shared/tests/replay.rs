//! Rolling-origin replay. Predict from earlier records only.
use chrono::NaiveDate;
use rust_decimal::Decimal as D;
use uuid::Uuid;
use yearcraft_shared::accuracy::{
    adaptive_beats_baseline, assess_evidence, interval_coverage, monthly, replay, scenario_band,
    weekly_pace, EvidenceInput, EvidenceQuality, OutcomeDirection, Point,
};
use yearcraft_shared::{cash::*, intelligence::*, planning, study::*, HabitItem};
fn date(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2028, m, d).unwrap()
}
#[test]
fn weekly_pace_requires_six_complete_periods() {
    let today = date(3, 1);
    let mut rows: Vec<_> = [2, 2, 2, 8, 2, 2]
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            (
                today - chrono::Duration::weeks(6 - i as i64),
                Some(D::from(n)),
            )
        })
        .collect();
    let result = weekly_pace(&rows, today).unwrap();
    assert_eq!(result.central, D::from(2));
    assert_eq!(result.median.mae, D::from(2));
    assert_eq!(result.last.mae, D::from(4));
    assert!(weekly_pace(&rows, date(3, 2)).is_none());
    rows[3].1 = None;
    assert!(weekly_pace(&rows, today).is_none());
}
#[test]
fn irregular_cash_flow_and_baseline_fallback() {
    let points = |values: [i32; 6]| {
        values
            .into_iter()
            .enumerate()
            .map(|(i, v)| (date(i as u32 + 1, 1), Some(D::from(v))))
            .collect::<Vec<_>>()
    };
    let mut rows = points([100, 100, 100, 150, 100, 100]);
    let result = monthly(&rows, date(7, 10)).unwrap();
    assert!(result.median_won);
    assert_eq!(result.median.mae.round_dp(2), D::new(1667, 2));
    assert_eq!(result.median.rmse.round_dp(2), D::new(2887, 2));
    assert_eq!(result.last.mae.round_dp(2), D::new(3333, 2));
    assert!(monthly(&rows, date(8, 1)).is_none());
    rows[2].1 = None;
    assert!(monthly(&rows, date(7, 1)).is_none());
    let rising = monthly(&points([100, 110, 120, 130, 140, 150]), date(7, 1)).unwrap();
    assert!(!rising.median_won);
    assert_eq!(rising.central, D::from(150));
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
    assert_eq!(score.rmse.round_dp(2), D::new(129099, 2));
    assert_eq!(
        replay(&rows, 31, |past, _| past.last()?.1)
            .unwrap()
            .mae
            .round_dp(2),
        D::new(1033333, 2)
    );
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
        recall: None,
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

#[test]
fn evidence_quality_scenario_bands_and_interval_coverage() {
    // Sample count alone never promotes 6+ observations to EstablishedPattern.
    assert_eq!(
        EvidenceQuality::from_samples(0),
        EvidenceQuality::InsufficientData
    );
    assert_eq!(
        EvidenceQuality::from_samples(2),
        EvidenceQuality::InsufficientData
    );
    assert_eq!(
        EvidenceQuality::from_samples(3),
        EvidenceQuality::LimitedEvidence
    );
    assert_eq!(
        EvidenceQuality::from_samples(6),
        EvidenceQuality::LimitedEvidence
    );

    // Multi-factor assessment requires sample size, completeness, recency, error bound, and baseline check.
    let strong = EvidenceInput {
        scored: 6,
        total_expected: 6,
        days_since_last: 2,
        max_age_days: 31,
        mae: D::from(10),
        scale: D::from(100),
        beats_or_matches_baseline: true,
    };
    assert_eq!(
        assess_evidence(&strong),
        EvidenceQuality::EstablishedPattern
    );
    assert_eq!(
        assess_evidence(&EvidenceInput {
            days_since_last: 45,
            ..strong
        }),
        EvidenceQuality::InsufficientData
    );
    assert_eq!(
        assess_evidence(&EvidenceInput {
            total_expected: 10,
            ..strong
        }),
        EvidenceQuality::LimitedEvidence
    );
    assert_eq!(
        assess_evidence(&EvidenceInput {
            mae: D::from(40),
            ..strong
        }),
        EvidenceQuality::LimitedEvidence
    );

    // Scenario bands strictly respect direction and keep expected between conservative & optimistic.
    assert!(scenario_band(
        D::from(1000),
        &[D::from(-50), D::from(50)],
        OutcomeDirection::HigherIsBetter
    )
    .is_none());
    let sav = scenario_band(
        D::from(1000),
        &[D::from(20), D::from(50), D::from(150)],
        OutcomeDirection::HigherIsBetter,
    )
    .unwrap();
    assert!(sav.conservative <= sav.expected && sav.expected <= sav.optimistic);
    assert_eq!(
        (sav.conservative, sav.expected, sav.optimistic),
        (D::from(1000), D::from(1000), D::from(1150))
    );

    let exp = scenario_band(
        D::from(1000),
        &[D::from(-100), D::from(0), D::from(150)],
        OutcomeDirection::LowerIsBetter,
    )
    .unwrap();
    assert!(exp.conservative >= exp.expected && exp.expected >= exp.optimistic);
    assert_eq!(
        (exp.conservative, exp.expected, exp.optimistic),
        (D::from(1150), D::from(1000), D::from(900))
    );

    // Interval stats separate invalid bounds (lo > hi) from legitimate forecast misses.
    assert_eq!(interval_coverage(&[]), None);
    let stats = interval_coverage(&[
        (D::from(900), D::from(1100), D::from(950)),
        (D::from(900), D::from(1100), D::from(1150)),
        (D::from(1200), D::from(1100), D::from(1150)), // invalid interval
        (D::from(900), D::from(1100), D::from(1000)),
    ])
    .unwrap();
    assert_eq!(
        (stats.total, stats.covered, stats.misses, stats.invalid),
        (4, 2, 1, 1)
    );
    assert_eq!(stats.coverage_pct.unwrap().round_dp(2), D::new(6667, 2));

    // Adaptive vs baseline MUST match identical observation dates, not merely counts.
    let same_dates = vec![date(4, 1), date(5, 1), date(6, 1)];
    let diff_dates = vec![date(3, 1), date(5, 1), date(6, 1)];
    let base = yearcraft_shared::accuracy::Score {
        scored: 3,
        skipped: 0,
        mae: D::from(20),
        rmse: D::from(25),
        bias: D::ZERO,
        evidence: EvidenceQuality::LimitedEvidence,
        fold_dates: same_dates.clone(),
    };
    let better = yearcraft_shared::accuracy::Score {
        scored: 3,
        skipped: 0,
        mae: D::from(15),
        rmse: D::from(25),
        bias: D::ZERO,
        evidence: EvidenceQuality::LimitedEvidence,
        fold_dates: same_dates,
    };
    let mismatched = yearcraft_shared::accuracy::Score {
        scored: 3,
        skipped: 0,
        mae: D::from(10),
        rmse: D::from(15),
        bias: D::ZERO,
        evidence: EvidenceQuality::LimitedEvidence,
        fold_dates: diff_dates,
    };
    assert!(adaptive_beats_baseline(&better, &base));
    assert!(!adaptive_beats_baseline(&mismatched, &base));
    assert!(!adaptive_beats_baseline(&base, &base));
}
