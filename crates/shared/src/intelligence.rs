//! Centralized, deterministic Personal Intelligence & Recommendation Engine.
//! - Zero paid AI APIs or external ML services.
//! - Exact `rust_decimal::Decimal` arithmetic for all financial projections.
//! - Explicit explainability, minimum sample sizes, and consent enforcement.

use crate::{format_money, GoalItem, HabitItem};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsightCategory {
    Finance,
    Goal,
    Scheduling,
    Habit,
    Wellness,
}

impl InsightCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Finance => "Finances",
            Self::Goal => "Goals",
            Self::Scheduling => "Schedule",
            Self::Habit => "Habits",
            Self::Wellness => "Wellness",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsightUrgency {
    Info,
    Attention,
    ActionNeeded,
}

impl InsightUrgency {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Info => "Insight",
            Self::Attention => "Heads up",
            Self::ActionNeeded => "Action suggested",
        }
    }
}

/// Real executable action linked to a recommendation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecommendationAction {
    CashReview {
        date: NaiveDate,
    },
    Schedule {
        starts: Vec<String>,
        minutes: i32,
    },
    CreateTask {
        title: String,
        due_date: Option<NaiveDate>,
    },
    OpenModule {
        href: String,
        label: String,
    },
}

/// Explainable, traceable recommendation generated strictly from real user records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recommendation {
    /// Deterministic deduplication key (persisted in `recommendation_feedback`).
    pub key: String,
    #[serde(default)]
    pub sources: Vec<uuid::Uuid>,
    #[serde(default)]
    pub as_of: Option<NaiveDate>,
    #[serde(default)]
    pub routine_limit: Option<i16>,
    pub category: InsightCategory,
    pub urgency: InsightUrgency,
    pub title: String,
    pub observation: String,
    pub supporting_data: String,
    pub reason: String,
    pub suggested_action_label: String,
    pub action: RecommendationAction,
    pub assumptions: String,
    pub module_href: String,
}

/// Per-user consent controls for the Personal Intelligence Engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelligencePreferences {
    pub enabled: bool,
    pub finance_enabled: bool,
    pub goals_enabled: bool,
    pub scheduling_enabled: bool,
    pub habits_enabled: bool,
    pub wellness_enabled: bool,
}

impl Default for IntelligencePreferences {
    fn default() -> Self {
        Self {
            enabled: true,
            finance_enabled: true,
            goals_enabled: true,
            scheduling_enabled: true,
            habits_enabled: true,
            wellness_enabled: false,
        }
    }
}

/// Exact decimal input for simulating a savings goal scenario (never mutates user data).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavingsSimulationInput {
    pub target_amount: Decimal,
    pub current_saved: Decimal,
    pub monthly_contribution: Decimal,
    pub months_remaining: u32,
}

/// Exact decimal output of a savings goal feasibility simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavingsSimulationResult {
    pub remaining_needed: Decimal,
    pub projected_total: Decimal,
    pub shortfall: Decimal,
    pub surplus: Decimal,
    pub required_monthly_contribution: Decimal,
    pub projected_months_at_current_rate: Option<u32>,
    pub is_on_track: bool,
}

/// Compute exact savings goal feasibility using `rust_decimal::Decimal`.
pub fn simulate_savings(input: &SavingsSimulationInput) -> SavingsSimulationResult {
    let target = input.target_amount.max(Decimal::ZERO);
    let saved = input.current_saved.max(Decimal::ZERO);
    let monthly = input.monthly_contribution.max(Decimal::ZERO);
    let months = Decimal::from(input.months_remaining);

    let remaining_needed = (target - saved).max(Decimal::ZERO);
    let projected_total = saved + monthly * months;
    let diff = projected_total - target;
    let shortfall = if diff < Decimal::ZERO {
        (-diff).round_dp(2)
    } else {
        Decimal::ZERO
    };
    let surplus = if diff > Decimal::ZERO {
        diff.round_dp(2)
    } else {
        Decimal::ZERO
    };

    let required_monthly_contribution = if input.months_remaining > 0 {
        (remaining_needed / months)
            .round_dp_with_strategy(2, rust_decimal::RoundingStrategy::ToPositiveInfinity)
    } else {
        remaining_needed.round_dp(2)
    };

    let projected_months_at_current_rate = if remaining_needed == Decimal::ZERO {
        Some(0)
    } else if monthly > Decimal::ZERO {
        let raw = remaining_needed / monthly;
        raw.ceil().to_string().parse::<u32>().ok()
    } else {
        None
    };

    SavingsSimulationResult {
        remaining_needed: remaining_needed.round_dp(2),
        projected_total: projected_total.round_dp(2),
        shortfall,
        surplus,
        required_monthly_contribution,
        projected_months_at_current_rate,
        is_on_track: shortfall == Decimal::ZERO,
    }
}

/// Snapshot of real user-authorized records evaluated by the intelligence engine.
pub struct IntelligenceInput<'a> {
    pub today: NaiveDate,
    pub currency: &'a str,
    pub prefs: &'a IntelligencePreferences,
    pub overdue: &'a [(uuid::Uuid, String)],
    pub habits: &'a [HabitItem],
    pub goals: &'a [GoalItem],
    pub savings: &'a [crate::SavingsGoal],
    pub previous_surplus: Option<Decimal>,
    pub sleep_sample_count: usize,
    pub avg_sleep_hours: Option<Decimal>,
}

/// Generate prioritized, explainable recommendations strictly from real records.
pub fn generate_recommendations(input: &IntelligenceInput<'_>) -> Vec<Recommendation> {
    if !input.prefs.enabled {
        return Vec::new();
    }
    let mut recs = Vec::new();

    // 1. Scheduling: open tasks due before the user's local date
    if input.prefs.scheduling_enabled {
        let overdue = input.overdue;
        if !overdue.is_empty() {
            let count = overdue.len();
            let first_title = &overdue[0].1;
            recs.push(Recommendation {
                sources: overdue.iter().map(|t| t.0).collect(),
                as_of: Some(input.today),
                routine_limit: None,
                key: format!("sched:overdue:{count}:{}", overdue[0].0),
                category: InsightCategory::Scheduling,
                urgency: InsightUrgency::ActionNeeded,
                title: format!(
                    "{count} overdue task{} need{} attention",
                    if count == 1 { "" } else { "s" },
                    if count == 1 { "s" } else { "" }
                ),
                observation: format!(
                    "Including \"{first_title}\", dated earlier than {}.",
                    input.today
                ),
                supporting_data: format!("{count} open tasks have due dates before today."),
                reason:
                    "Unresolved past-due items crowd mental bandwidth and hide true priorities."
                        .into(),
                suggested_action_label: "Review in Today".into(),
                action: RecommendationAction::OpenModule {
                    href: "/Today".into(),
                    label: "Open Today".into(),
                },
                assumptions: "Based on open tasks with explicit due dates.".into(),
                module_href: "/Today".into(),
            });
        }
    }

    // 2. Goals: approaching deadline with low progress
    if input.prefs.goals_enabled {
        for goal in input.goals.iter().filter(|g| g.progress < 100) {
            if let Some(target_date) = goal.target_date {
                let days_left = (target_date - input.today).num_days();
                if (0..=14).contains(&days_left) && goal.progress < 65 {
                    recs.push(Recommendation {
                        sources:vec![goal.id],as_of:Some(input.today),routine_limit:None,
                        key: format!("goal:at_risk:{}", goal.id),
                        category: InsightCategory::Goal,
                        urgency: InsightUrgency::ActionNeeded,
                        title: format!("\"{}\" is approaching its deadline", goal.title),
                        observation: format!(
                            "{}% complete with {} day{} remaining.",
                            goal.progress,
                            days_left,
                            if days_left == 1 { "" } else { "s" }
                        ),
                        supporting_data: format!("Target date: {target_date}; recorded progress: {}%.", goal.progress),
                        reason: "Breaking the next step into one concrete task makes timely progress realistic.".into(),
                        suggested_action_label: "Create next-step task".into(),
                        action: RecommendationAction::CreateTask {
                            title: format!("Next step for {}", goal.title),
                            due_date: Some(input.today),
                        },
                        assumptions: "Based on goal target date and current recorded percentage.".into(),
                        module_href: format!("/Goals/{}", goal.id),
                    });
                }
            }
        }
    }

    if input.prefs.finance_enabled {
        let mut total = Decimal::ZERO;
        let mut dated = Vec::new();
        for goal in input
            .savings
            .iter()
            .filter(|g| g.current_amount < g.target_amount)
        {
            let Some(date) = goal.target_date else {
                continue;
            };
            // Contributions occur at month end, including today if it is a month end.
            let remaining = goal.target_amount - goal.current_amount;
            let (months, needed) = crate::cash::installment(input.today, date, remaining);
            total += needed;
            dated.push((goal, date, months, remaining, needed));
        }
        for (goal, date, months, remaining, needed) in dated {
            let money = |amount| format_money(amount, input.currency);
            let comparison = match input.previous_surplus {
                Some(net) if total > net => format!(
                    "All dated goals require {} per month. Last month's recorded net flow was {}.",
                    money(total),
                    money(net)
                ),
                Some(_) => String::from("Recorded cash flow alone cannot establish affordability."),
                None => String::from(
                    "Last month lacks recorded income or expenses. Capacity is unknown.",
                ),
            };
            recs.push(Recommendation{
                sources:vec![goal.id],as_of:Some(input.today),routine_limit:None,
                key:format!("fin:deadline:{}:{date}:{}",goal.id,goal.target_amount),
                category:InsightCategory::Finance,
                urgency:if months==0||input.previous_surplus.is_some_and(|net|total>net){InsightUrgency::Attention}else{InsightUrgency::Info},
                title:format!("Review the savings plan for {}",goal.title),
                observation:if months==0 {format!("{} remains to reach the target dated {date}. No month-end deposits remain.",money(remaining))}
                    else{format!("Reaching the target by {date} requires {} across each of {months} month-end deposits.",money(needed))},
                supporting_data:format!("Recorded savings {} of {}. {comparison}",money(goal.current_amount),money(goal.target_amount)),
                reason:"Check essential costs and competing goals before choosing a contribution or extending the timeline.".into(),
                suggested_action_label:"Compare scenarios".into(),
                action:RecommendationAction::OpenModule{href:"/Finances".into(),label:"Open Finances".into()},
                assumptions:"Equal month-end deposits starting this month, no interest. Undated goals and unrecorded commitments are excluded. These amounts are requirements, not available funds.".into(),
                module_href:"/Finances".into()
            });
        }
    }

    // 4. Habits: gentle consistency note (never punitive)
    if input.prefs.habits_enabled && !input.habits.is_empty() {
        let mut due = input
            .habits
            .iter()
            .filter(|h| h.needs_checkin())
            .collect::<Vec<_>>();
        let total = due.len();
        if total >= 3 && !input.habits.iter().any(|h| h.completed_today) {
            let partial = |h: &HabitItem| remaining(h.quantity, h.recorded_target);
            due.sort_by_key(|h| partial(h).is_none());
            let h = due[0];
            let detail = partial(h)
                .map(|left| {
                    format!(
                        " You have {left} {} left against today's recorded target.",
                        h.recorded_unit.as_deref().unwrap_or("units")
                    )
                })
                .unwrap_or_default();
            recs.push(Recommendation {
                sources: due.iter().map(|h| h.id).collect(),
                as_of: Some(input.today),
                routine_limit: Some(due[0].target_per_week),
                key: format!(
                    "habit:gentle_start:{}:{}",
                    due[0].id, due[0].target_per_week
                ),
                category: InsightCategory::Habit,
                urgency: InsightUrgency::Info,
                title: if detail.is_empty() {"Start with one small habit today"} else {"Continue a habit you already started"}.into(),
                observation: format!("{total} scheduled habits are open today.{detail}"),
                supporting_data: format!(
                    "{total} scheduled habits. {} has a target of {} days per week. In 28 days, {} completions and {} intentional skips were recorded. Missing entries are unknown.",
                    h.name,h.target_per_week,h.recent_done,h.recent_skips
                ),
                reason: "Small momentum matters more than perfection — pick the easiest one first."
                    .into(),
                suggested_action_label: "View habits".into(),
                action: RecommendationAction::OpenModule {
                    href: "/Today".into(),
                    label: "Open Today".into(),
                },
                assumptions: "Rest days and intentionally paused habits are never penalized."
                    .into(),
                module_href: "/Today".into(),
            });
        }
    }

    // 5. Wellness: only when consent is enabled AND minimum sample size (>= 5) is met
    if input.prefs.wellness_enabled && (5..=14).contains(&input.sleep_sample_count) {
        if let Some(avg_sleep) = input.avg_sleep_hours {
            let threshold = Decimal::from(65) / Decimal::from(10); // 6.5 hours
            if avg_sleep >= Decimal::ZERO && avg_sleep < threshold {
                recs.push(Recommendation {
                    sources: vec![],
                    as_of: Some(input.today),
                    routine_limit: None,
                    key: "wellness:sleep_consistency".into(),
                    category: InsightCategory::Wellness,
                    urgency: InsightUrgency::Info,
                    title: "Recent sleep entries average under 6.5 hours".into(),
                    observation: format!(
                        "Across {} recorded logs, average sleep is {:.1} hours.",
                        input.sleep_sample_count, avg_sleep
                    ),
                    supporting_data: format!(
                        "{} logged nights in the last 14 days (minimum 5 required).",
                        input.sleep_sample_count
                    ),
                    reason:
                        "Recorded pattern observation only — correlation does not imply causation."
                            .into(),
                    suggested_action_label: "Review Health".into(),
                    action: RecommendationAction::OpenModule {
                        href: "/Health".into(),
                        label: "Open Health".into(),
                    },
                    assumptions: "Informational only; not medical advice or diagnosis.".into(),
                    module_href: "/Health".into(),
                });
            }
        }
    }

    recs.sort_by_key(|a| std::cmp::Reverse(a.urgency));
    recs
}

fn remaining(done: Option<i32>, target: Option<i32>) -> Option<i32> {
    let (done, target) = (done?, target?);
    if done > 0 && target > done {
        Some(target - done)
    } else {
        None
    }
}

#[test]
fn partial_uses_only_recorded_targets() {
    assert_eq!(remaining(Some(3), Some(8)), Some(5));
    assert_eq!(remaining(Some(3), None), None);
    assert_eq!(remaining(None, Some(8)), None);
    assert_eq!(remaining(Some(9), Some(8)), None);
}

pub type WeekdayPair = (
    uuid::Uuid,
    uuid::Uuid,
    Option<Decimal>,
    Option<Decimal>,
    i16,
    i16,
    i32,
    i32,
);
pub fn add_weekday_evidence(sleep: &mut Recommendation, pairs: &[WeekdayPair]) {
    let mut comparisons = Vec::new();
    for (name, values) in [
        (
            "sleep hours",
            pairs.iter().map(|p| (p.2, p.3)).collect::<Vec<_>>(),
        ),
        (
            "water glasses",
            pairs
                .iter()
                .map(|p| (Some(p.4.into()), Some(p.5.into())))
                .collect(),
        ),
        (
            "steps",
            pairs
                .iter()
                .map(|p| (Some(p.6.into()), Some(p.7.into())))
                .collect(),
        ),
    ] {
        if let Some(summary) = paired_summary(name, &values) {
            comparisons.push(summary);
        }
    }
    if !comparisons.is_empty() {
        sleep.supporting_data.push_str(&format!(" Matched weekdays, previous week to latest seven days (medians): {}. Zero or absent entries excluded because default zeros can be ambiguous. No causal inference.",comparisons.join(", ")));
        sleep.sources.extend(pairs.iter().flat_map(|p| [p.0, p.1]));
        sleep.sources.sort_unstable();
        sleep.sources.dedup();
    }
}
pub fn paired_summary(name: &str, values: &[(Option<Decimal>, Option<Decimal>)]) -> Option<String> {
    let (mut a, mut b): (Vec<_>, Vec<_>) = values
        .iter()
        .filter_map(|&(a, b)| Some((a?, b?)))
        .filter(|&(a, b)| a > Decimal::ZERO && b > Decimal::ZERO)
        .unzip();
    let n = a.len();
    if !(5..=7).contains(&n) {
        return None;
    }
    let median = |v: &mut Vec<Decimal>| {
        v.sort();
        (v[(n - 1) / 2] + v[n / 2]) / Decimal::from(2)
    };
    Some(format!(
        "{name} {} to {} ({n} pairs)",
        median(&mut a),
        median(&mut b)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_payments_cover_the_last_cent() {
        let result = simulate_savings(&SavingsSimulationInput {
            target_amount: Decimal::from(100),
            current_saved: Decimal::ZERO,
            monthly_contribution: Decimal::new(3333, 2),
            months_remaining: 3,
        });
        assert_eq!(result.shortfall, Decimal::new(1, 2));
        assert_eq!(result.required_monthly_contribution, Decimal::new(3334, 2));
    }

    #[test]
    fn dated_goals_share_one_cash_flow_comparison() {
        let day = NaiveDate::from_ymd_opt(2028, 1, 1).unwrap();
        let goal = crate::SavingsGoal {
            id: uuid::Uuid::nil(),
            user_id: uuid::Uuid::nil(),
            title: "Study".into(),
            current_amount: Decimal::from(100),
            target_amount: Decimal::from(300),
            target_date: NaiveDate::from_ymd_opt(2028, 2, 29),
        };
        let other = crate::SavingsGoal {
            id: uuid::Uuid::from_u128(1),
            ..goal.clone()
        };
        let rows = generate_recommendations(&IntelligenceInput {
            today: day,
            currency: "INR",
            prefs: &Default::default(),
            overdue: &[],
            habits: &[],
            goals: &[],
            savings: &[goal, other],
            previous_surplus: Some(Decimal::from(150)),
            sleep_sample_count: 0,
            avg_sleep_hours: None,
        });
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0].key, rows[1].key);
        assert!(rows.iter().all(|r| r.urgency == InsightUrgency::Attention
            && r.observation.contains("2 month-end")
            && r.supporting_data
                .contains(&format_money(Decimal::from(200), "INR"))));
    }

    #[test]
    fn exact_laptop_savings_shortfall_example() {
        // ₹80,000 laptop, ₹32,000 saved, ₹10,000/month, 4 months left -> ₹8,000 shortfall, ₹12,000/month needed.
        let res = simulate_savings(&SavingsSimulationInput {
            target_amount: Decimal::from(80_000),
            current_saved: Decimal::from(32_000),
            monthly_contribution: Decimal::from(10_000),
            months_remaining: 4,
        });
        assert_eq!(res.remaining_needed, Decimal::from(48_000));
        assert_eq!(res.projected_total, Decimal::from(72_000));
        assert_eq!(res.shortfall, Decimal::from(8_000));
        assert_eq!(res.required_monthly_contribution, Decimal::from(12_000));
        assert_eq!(res.projected_months_at_current_rate, Some(5));
        assert!(!res.is_on_track);
    }

    #[test]
    fn wellness_requires_minimum_sample_size_and_respects_consent() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        assert!(!IntelligencePreferences::default().wellness_enabled);
        let mut prefs = IntelligencePreferences {
            wellness_enabled: true,
            ..Default::default()
        };

        // Fewer than 5 samples -> no wellness insight
        let small = generate_recommendations(&IntelligenceInput {
            today,
            currency: "INR",
            prefs: &prefs,
            overdue: &[],
            habits: &[],
            goals: &[],
            savings: &[],
            previous_surplus: None,
            sleep_sample_count: 3,
            avg_sleep_hours: Some(Decimal::from(5)),
        });
        assert!(small
            .iter()
            .all(|r| r.category != InsightCategory::Wellness));

        // 6 samples with consent -> insight surfaced
        let enough = generate_recommendations(&IntelligenceInput {
            today,
            currency: "INR",
            prefs: &prefs,
            overdue: &[],
            habits: &[],
            goals: &[],
            savings: &[],
            previous_surplus: None,
            sleep_sample_count: 6,
            avg_sleep_hours: Some(Decimal::from(5)),
        });
        assert!(enough
            .iter()
            .any(|r| r.category == InsightCategory::Wellness));

        // Disabled wellness consent -> strictly excluded
        prefs.wellness_enabled = false;
        let disabled = generate_recommendations(&IntelligenceInput {
            today,
            currency: "INR",
            prefs: &prefs,
            overdue: &[],
            habits: &[],
            goals: &[],
            savings: &[],
            previous_surplus: None,
            sleep_sample_count: 6,
            avg_sleep_hours: Some(Decimal::from(5)),
        });
        assert!(disabled
            .iter()
            .all(|r| r.category != InsightCategory::Wellness));
    }
}
