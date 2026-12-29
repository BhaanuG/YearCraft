//! Centralized, deterministic Personal Intelligence & Recommendation Engine.
//! - Zero paid AI APIs or external ML services.
//! - Exact `rust_decimal::Decimal` arithmetic for all financial projections.
//! - Explicit explainability, minimum sample sizes, and consent enforcement.

use crate::{format_money, GoalItem, HabitItem, TaskItem};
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
    pub tasks: &'a [TaskItem],
    pub habits: &'a [HabitItem],
    pub goals: &'a [GoalItem],
    pub net_balance: Decimal,
    pub savings_target: Option<(String, Decimal)>,
    pub monthly_income: Decimal,
    pub monthly_expenses: Decimal,
    pub sleep_sample_count: usize,
    pub avg_sleep_hours: Option<Decimal>,
}

/// Generate prioritized, explainable recommendations strictly from real records.
pub fn generate_recommendations(input: &IntelligenceInput<'_>) -> Vec<Recommendation> {
    if !input.prefs.enabled {
        return Vec::new();
    }
    let mut recs = Vec::new();

    // 1. Scheduling: overdue tasks & overloaded days
    if input.prefs.scheduling_enabled {
        let overdue: Vec<&TaskItem> = input
            .tasks
            .iter()
            .filter(|t| !t.completed && t.due_date.map(|d| d < input.today).unwrap_or(false))
            .collect();
        if !overdue.is_empty() {
            let count = overdue.len();
            let first_title = overdue[0].title.clone();
            recs.push(Recommendation {
                key: format!("sched:overdue:{count}:{}", overdue[0].id),
                category: InsightCategory::Scheduling,
                urgency: InsightUrgency::ActionNeeded,
                title: format!(
                    "{count} overdue task{} need attention",
                    if count == 1 { "" } else { "s" }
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

        let due_today = input
            .tasks
            .iter()
            .filter(|t| !t.completed && t.due_date == Some(input.today))
            .count();
        if due_today >= 6 {
            recs.push(Recommendation {
                key: format!("sched:overloaded:{}", input.today),
                category: InsightCategory::Scheduling,
                urgency: InsightUrgency::Attention,
                title: "Today looks heavily loaded".into(),
                observation: format!("{due_today} open tasks are scheduled for today."),
                supporting_data: format!("Threshold: 6+ open tasks due on {}.", input.today),
                reason:
                    "Choosing 2–3 key priorities improves completion and reduces end-of-day stress."
                        .into(),
                suggested_action_label: "Reschedule in Calendar".into(),
                action: RecommendationAction::OpenModule {
                    href: "/Calendar".into(),
                    label: "Open Calendar".into(),
                },
                assumptions: "Task duration estimates are not yet set; count-based heuristic."
                    .into(),
                module_href: "/Calendar".into(),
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

    // 3. Finances: savings goal feasibility (exact Decimal math)
    if input.prefs.finance_enabled {
        if let Some((goal_name, target)) = &input.savings_target {
            if *target > Decimal::ZERO && input.net_balance < *target {
                let monthly_net =
                    (input.monthly_income - input.monthly_expenses).max(Decimal::ZERO);
                let sim = simulate_savings(&SavingsSimulationInput {
                    target_amount: *target,
                    current_saved: input.net_balance.max(Decimal::ZERO),
                    monthly_contribution: monthly_net,
                    months_remaining: 4,
                });
                if !sim.is_on_track {
                    recs.push(Recommendation {
                        key: format!("fin:savings_gap:{}", goal_name.to_ascii_lowercase().replace(' ', "_")),
                        category: InsightCategory::Finance,
                        urgency: InsightUrgency::Attention,
                        title: format!("Savings goal \"{goal_name}\" has a projected shortfall"),
                        observation: format!(
                            "Repeating the previous month's recorded surplus ({}/mo) for four months leaves a gap of {}.",
                            format_money(monthly_net, input.currency),
                            format_money(sim.shortfall, input.currency),
                        ),
                        supporting_data: format!(
                            "Saved: {} / Target: {} (Remaining: {}). Required for 4 months: {}/mo.",
                            format_money(input.net_balance.max(Decimal::ZERO), input.currency),
                            format_money(*target, input.currency),
                            format_money(sim.remaining_needed, input.currency),
                            format_money(sim.required_monthly_contribution, input.currency),
                        ),
                        reason: "This scenario uses the amount recorded on this savings goal.".into(),
                        suggested_action_label: "Open Finances".into(),
                        action: RecommendationAction::OpenModule {
                            href: "/Finances".into(),
                            label: "Review Finances".into(),
                        },
                        assumptions: "Illustration only. Assumes four months of the same surplus, all allocated here. Missing expenses or other commitments reduce capacity.".into(),
                        module_href: "/Finances".into(),
                    });
                }
            }
        }
    }

    // 4. Habits: gentle consistency note (never punitive)
    if input.prefs.habits_enabled && !input.habits.is_empty() {
        let open_count = input.habits.iter().filter(|h| !h.completed_today).count();
        let total = input.habits.len();
        if open_count == total && total >= 3 {
            recs.push(Recommendation {
                key: format!("habit:gentle_start:{}", input.today),
                category: InsightCategory::Habit,
                urgency: InsightUrgency::Info,
                title: "Start with one small habit today".into(),
                observation: format!("All {total} habits are still open for today."),
                supporting_data: format!("{total} active habits configured."),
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
    if input.prefs.wellness_enabled && input.sleep_sample_count >= 5 {
        if let Some(avg_sleep) = input.avg_sleep_hours {
            let threshold = Decimal::from(65) / Decimal::from(10); // 6.5 hours
            if avg_sleep < threshold {
                recs.push(Recommendation {
                    key: "wellness:sleep_consistency".into(),
                    category: InsightCategory::Wellness,
                    urgency: InsightUrgency::Info,
                    title: "Recent sleep entries average under 6.5 hours".into(),
                    observation: format!(
                        "Across {} recorded logs, average sleep is {:.1} hours.",
                        input.sleep_sample_count, avg_sleep
                    ),
                    supporting_data: format!(
                        "Sample size: {} nights (minimum 5 required).",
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
            tasks: &[],
            habits: &[],
            goals: &[],
            net_balance: Decimal::ZERO,
            savings_target: None,
            monthly_income: Decimal::ZERO,
            monthly_expenses: Decimal::ZERO,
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
            tasks: &[],
            habits: &[],
            goals: &[],
            net_balance: Decimal::ZERO,
            savings_target: None,
            monthly_income: Decimal::ZERO,
            monthly_expenses: Decimal::ZERO,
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
            tasks: &[],
            habits: &[],
            goals: &[],
            net_balance: Decimal::ZERO,
            savings_target: None,
            monthly_income: Decimal::ZERO,
            monthly_expenses: Decimal::ZERO,
            sleep_sample_count: 6,
            avg_sleep_hours: Some(Decimal::from(5)),
        });
        assert!(disabled
            .iter()
            .all(|r| r.category != InsightCategory::Wellness));
    }
}
