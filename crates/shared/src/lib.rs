//! Shared domain models, DTOs, validation, and pure calculations for YearCraft.

pub mod accuracy;
pub mod calc;
pub mod cash;
pub mod planning;
pub mod schedule;
pub mod vault;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub description: String,
    pub deadline: Option<chrono::NaiveDate>,
    pub work: Vec<ProjectWork>,
    pub id: uuid::Uuid,
    pub name: String,
    pub revision: i64,
    pub archived: bool,
    pub goals: Vec<String>,
    pub tasks: Vec<uuid::Uuid>,
    pub completed: i64,
    pub total: i64,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ProjectWork {
    pub id: uuid::Uuid,
    pub title: String,
    pub completed: bool,
    pub blocked_by: Option<String>,
    pub estimate: Option<i32>,
    pub minutes: i64,
    pub milestone: bool,
    pub due: Option<chrono::NaiveDate>,
    pub finished: Option<chrono::DateTime<chrono::Utc>>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Portfolio {
    pub projects: Vec<Project>,
    pub tasks: Vec<(uuid::Uuid, String)>,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ProjectEdit {
    #[serde(default)]
    pub description: String,
    pub deadline: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub markers: Vec<uuid::Uuid>,
    pub id: Option<uuid::Uuid>,
    pub revision: i64,
    pub name: String,
    pub archived: bool,
    pub tasks: Vec<uuid::Uuid>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct GoalLinks {
    pub goal: uuid::Uuid,
    pub tasks: Vec<uuid::Uuid>,
    pub habit: Option<uuid::Uuid>,
    pub savings: Option<uuid::Uuid>,
    pub project: String,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct LinkChoices {
    pub plans: Vec<GoalLinks>,
    pub tasks: Vec<(uuid::Uuid, String)>,
    pub habits: Vec<(uuid::Uuid, String)>,
    pub savings: Vec<(uuid::Uuid, String)>,
}
pub mod calendar_import;
pub mod environment;
pub mod ical;
pub mod intelligence;
pub mod ledger;
pub mod local;
pub mod nlp;
pub mod occasions;
pub mod study;
pub mod validation;
pub mod wellness;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hours {
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub weekdays: String,
    pub pause: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskPlan {
    pub id: Uuid,
    pub estimate_minutes: Option<i32>,
    pub prerequisite: Option<Uuid>,
    pub priority: i16,
    pub due_date: Option<NaiveDate>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanningData {
    pub templates: Vec<(Uuid, String)>,
    pub hours: Option<Hours>,
    pub tasks: Vec<TaskPlan>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanningChange {
    Hours(Hours),
    Task(TaskPlan),
    SaveTemplate(Uuid),
    UseTemplate(Uuid),
    DeleteTemplate(Uuid),
    Organize { ids: Vec<Uuid>, edit: TaskEdit },
    Disable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskEdit {
    Parent(Option<Uuid>),
    Tags(Vec<String>),
    Category(String),
    Priority(i16),
    StopRepeating,
}

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ValidationError {
    #[error("{0}")]
    Invalid(String),
}

/// Per-user customizable daily targets and local-time phase boundaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonalTargets {
    pub water_target_glasses: i16,
    pub steps_target: i32,
    pub sleep_target_hours: f32,
    pub focus_target_minutes: i32,
    pub morning_start_hour: i16,
    pub afternoon_start_hour: i16,
    pub evening_start_hour: i16,
    pub night_start_hour: i16,
}

impl Default for PersonalTargets {
    fn default() -> Self {
        Self {
            water_target_glasses: 8,
            steps_target: 8000,
            sleep_target_hours: 8.0,
            focus_target_minutes: 90,
            morning_start_hour: 4,
            afternoon_start_hour: 12,
            evening_start_hour: 17,
            night_start_hour: 21,
        }
    }
}

/// Recorded Focus Studio session (Pomodoro, deep work, break, or stopwatch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusSession {
    pub local_start: chrono::NaiveDateTime,
    pub today: bool,
    pub interruptions: i32,
    pub id: Uuid,
    pub user_id: Uuid,
    pub task_id: Option<Uuid>,
    pub mode: String,
    pub planned_minutes: i32,
    pub actual_minutes: i32,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateFocusSessionRequest {
    pub session_id: Uuid,
    pub owner: Uuid,
    pub interruptions: i32,
    pub paused_ms: i64,
    pub task_id: Option<Uuid>,
    pub mode: String,
    pub planned_minutes: i32,
    pub actual_minutes: i32,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub notes: Option<String>,
}

/// Five-option mood scale matching the annual "Year in Dots" visualization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoodLevel {
    Radiant,
    Good,
    Okay,
    Low,
    Rough,
}

impl MoodLevel {
    pub const ALL: [MoodLevel; 5] = [
        MoodLevel::Radiant,
        MoodLevel::Good,
        MoodLevel::Okay,
        MoodLevel::Low,
        MoodLevel::Rough,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            MoodLevel::Radiant => "radiant",
            MoodLevel::Good => "good",
            MoodLevel::Okay => "okay",
            MoodLevel::Low => "low",
            MoodLevel::Rough => "rough",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            MoodLevel::Radiant => "Radiant",
            MoodLevel::Good => "Good",
            MoodLevel::Okay => "Okay",
            MoodLevel::Low => "Low",
            MoodLevel::Rough => "Rough",
        }
    }

    pub fn color_hex(&self) -> &'static str {
        match self {
            MoodLevel::Radiant => "#10b981",
            MoodLevel::Good => "#6366f1",
            MoodLevel::Okay => "#f59e0b",
            MoodLevel::Low => "#f97316",
            MoodLevel::Rough => "#ef4444",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "radiant" => Some(MoodLevel::Radiant),
            "good" => Some(MoodLevel::Good),
            "okay" => Some(MoodLevel::Okay),
            "low" => Some(MoodLevel::Low),
            "rough" => Some(MoodLevel::Rough),
            _ => None,
        }
    }
}

/// Time-of-day atmospheric scenes for the mountain backdrop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    Auto,
    Dawn,
    Morning,
    Afternoon,
    Sunset,
    Night,
}

impl SceneKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SceneKind::Auto => "auto",
            SceneKind::Dawn => "dawn",
            SceneKind::Morning => "morning",
            SceneKind::Afternoon => "afternoon",
            SceneKind::Sunset => "sunset",
            SceneKind::Night => "night",
        }
    }

    pub fn from_hour(hour: u32) -> Self {
        match hour {
            5..=7 => SceneKind::Dawn,
            8..=11 => SceneKind::Morning,
            12..=16 => SceneKind::Afternoon,
            17..=20 => SceneKind::Sunset,
            _ => SceneKind::Night,
        }
    }
}

/// Authenticated user summary (never contains password hash).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: Uuid,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

/// User-level preferences collected during onboarding and editable in Settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub hidden_home: Vec<String>,
    pub user_id: Uuid,
    pub display_name: String,
    pub year_word: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub theme_mode: String,
    pub scene_preference: String,
    pub reduced_motion: bool,
    pub timezone: String,
    pub onboarding_completed: bool,
    pub notifications_enabled: bool,
}

/// Onboarding submission collected before entering the main planner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingRequest {
    pub display_name: String,
    pub year_word: String,
    pub goals: Vec<String>,
    pub habits: Vec<String>,
    pub primary_color: String,
    pub secondary_color: String,
    pub timezone: Option<String>,
}

/// A daily task item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskItem {
    pub parent_id: Option<Uuid>,
    pub category: String,
    pub tags: Vec<String>,
    pub focus_minutes: i64,
    pub recurrence: Option<String>,
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub notes: Option<String>,
    pub completed: bool,
    pub priority: i16,
    pub due_date: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub recurrence: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub priority: Option<i16>,
    pub due_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTaskRequest {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub completed: Option<bool>,
    pub priority: Option<i16>,
    pub due_date: Option<NaiveDate>,
}

/// A trackable daily habit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HabitItem {
    pub prompt_at: Option<NaiveTime>,
    pub quantity_target: Option<i32>,
    pub unit: Option<String>,
    pub quantity: Option<i32>,
    pub recorded_target: Option<i32>,
    pub recorded_unit: Option<String>,
    pub routine: String,
    pub weekdays: String,
    pub scheduled_today: bool,
    pub skipped_today: bool,
    pub recent_skips: i64,
    pub recent_done: i64,
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub target_per_week: i16,
    pub active: bool,
    pub sort_order: i32,
    pub current_streak: u32,
    pub completed_today: bool,
    pub week_dots: Vec<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateHabitRequest {
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub target_per_week: Option<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleHabitRequest {
    pub quantity: Option<i32>,
    pub expected_target: Option<i32>,
    pub expected_unit: Option<String>,
    #[serde(default)]
    pub skipped: bool,
    pub logged_on: NaiveDate,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutinePlan {
    pub prompt_at: Option<NaiveTime>,
    pub quantity_target: Option<i32>,
    pub unit: Option<String>,
    pub routine: String,
    pub weekdays: String,
    pub position: i32,
    pub target: i16,
}

impl HabitItem {
    pub fn needs_checkin(&self) -> bool {
        self.scheduled_today
            && !self.skipped_today
            && !self.completed_today
            && self.week_dots.iter().filter(|d| **d).count() < self.target_per_week as usize
    }
}

/// Daily mood log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyMood {
    pub id: Uuid,
    pub user_id: Uuid,
    pub logged_on: NaiveDate,
    pub mood: MoodLevel,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertMoodRequest {
    pub logged_on: NaiveDate,
    pub mood: MoodLevel,
    pub note: Option<String>,
}

/// Personal journal entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: Uuid,
    pub user_id: Uuid,
    pub entry_date: NaiveDate,
    pub title: String,
    pub content: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertJournalRequest {
    pub previous: Option<DateTime<Utc>>,
    pub entry_date: NaiveDate,
    pub title: String,
    pub content: String,
}

/// Calendar event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub event_date: NaiveDate,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub category: String,
    pub color: String,
    pub all_day: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCalendarEventRequest {
    pub weeks: Option<i32>,
    pub title: String,
    pub description: Option<String>,
    pub event_date: NaiveDate,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub category: Option<String>,
    pub color: Option<String>,
    pub all_day: Option<bool>,
}

/// Daily health metrics (water, sleep, steps).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthLog {
    pub id: Uuid,
    pub user_id: Uuid,
    pub logged_on: NaiveDate,
    pub water_glasses: i16,
    pub sleep_hours: Option<Decimal>,
    pub sleep_quality: Option<i16>,
    pub steps: i32,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertHealthLogRequest {
    pub logged_on: NaiveDate,
    pub water_glasses: i16,
    pub sleep_hours: Option<Decimal>,
    pub sleep_quality: Option<i16>,
    pub steps: i32,
    pub notes: Option<String>,
}

/// Workout entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub logged_on: NaiveDate,
    pub workout_type: String,
    pub duration_minutes: i32,
    pub calories: Option<i32>,
    pub notes: Option<String>,
}

pub const WORKOUT_TYPES: [&str; 9] = [
    "Walk", "Run", "Gym", "Yoga", "Pilates", "Dance", "Cycle", "Swim", "Other",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWorkoutRequest {
    pub logged_on: NaiveDate,
    pub workout_type: String,
    pub duration_minutes: i32,
    pub calories: Option<i32>,
    pub notes: Option<String>,
}

/// Meal or grocery checklist item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MealItem {
    pub id: Uuid,
    pub logged_on: NaiveDate,
    pub meal_type: String,
    pub description: String,
    pub checked: bool,
}

/// Goal and milestone items.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalMilestone {
    #[serde(default)]
    pub completed_at: Option<DateTime<Utc>>,
    pub id: Uuid,
    pub goal_id: Uuid,
    pub title: String,
    pub completed: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub category: String,
    pub progress: i16,
    pub is_primary: bool,
    pub target_date: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub milestones: Vec<GoalMilestone>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGoalRequest {
    pub title: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub is_primary: Option<bool>,
    pub target_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGoalProgressRequest {
    pub progress: i16,
}

/// Financial transaction using exact decimal arithmetic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTransaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub amount: Decimal,
    pub category: String,
    pub is_income: bool,
    pub description: Option<String>,
    pub occurred_on: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTransactionRequest {
    pub amount: Decimal,
    pub category: String,
    pub is_income: bool,
    pub description: Option<String>,
    pub occurred_on: NaiveDate,
}

/// Monthly budget category limit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub month_year: String,
    pub category: String,
    pub limit_amount: Decimal,
}

/// Savings goal powering the interactive savings jar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavingsGoal {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub target_amount: Decimal,
    pub current_amount: Decimal,
    pub target_date: Option<NaiveDate>,
}

/// Summary computed strictly with `Decimal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceSummary {
    pub total_income: Decimal,
    pub total_expenses: Decimal,
    pub net_balance: Decimal,
}

/// Supported display currencies for multi-region finance tracking.
/// Tuple: (ISO code, symbol, display label, decimal places).
pub const CURRENCIES: [(&str, &str, &str, u32); 10] = [
    ("USD", "$", "USD ($) — US Dollar", 2),
    ("INR", "₹", "INR (₹) — Indian Rupee", 2),
    ("EUR", "€", "EUR (€) — Euro", 2),
    ("GBP", "£", "GBP (£) — British Pound", 2),
    ("JPY", "¥", "JPY (¥) — Japanese Yen", 0),
    ("CAD", "C$", "CAD (C$) — Canadian Dollar", 2),
    ("AUD", "A$", "AUD (A$) — Australian Dollar", 2),
    ("SGD", "S$", "SGD (S$) — Singapore Dollar", 2),
    ("AED", "AED ", "AED — UAE Dirham", 2),
    ("CHF", "CHF ", "CHF — Swiss Franc", 2),
];

/// Format an exact `Decimal` amount with the chosen ISO currency code.
pub fn format_money(amount: Decimal, code: &str) -> String {
    let (_, symbol, _, dp) = CURRENCIES
        .iter()
        .find(|(c, _, _, _)| c.eq_ignore_ascii_case(code))
        .copied()
        .unwrap_or(CURRENCIES[0]);
    if dp == 0 {
        format!("{symbol}{:.0}", amount.round_dp(0))
    } else {
        format!("{symbol}{:.2}", amount.round_dp(dp))
    }
}

/// Escape a CSV cell value and neutralize spreadsheet formula injection (`=`, `+`, `-`, `@`, tab, CR).
pub fn sanitize_csv_cell(value: &str) -> String {
    let needs_prefix = value
        .chars()
        .next()
        .map(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'))
        .unwrap_or(false);
    let safe = if needs_prefix {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// Real monthly activity rollup powering the Monthly Reset workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlySummary {
    pub month_year: String,
    pub tasks_completed: i64,
    pub habit_checkins: i64,
    pub goals_completed: i64,
    pub moods_logged: i64,
    pub total_income: Decimal,
    pub total_expenses: Decimal,
    pub net_balance: Decimal,
}

/// Real authenticated dashboard overview powering `/Home`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub hidden_home: Vec<String>,
    pub onboarding_completed: bool,
    pub open_tasks: i64,
    pub completed_tasks_today: i64,
    pub active_habits: i64,
    pub habits_done_today: i64,
    pub upcoming_events: Vec<CalendarEvent>,
    pub overall_goal_progress: u8,
    pub active_goals: i64,
    pub finance_summary: FinanceSummary,
    pub water_today: i16,
    pub steps_today: i32,
    pub sleep_hours_today: Option<Decimal>,
    pub latest_journal_excerpt: Option<String>,
    pub currency: String,
    pub planning_year: i16,
}

/// Content planning item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub body: String,
    pub platform: String,
    pub status: String,
    pub scheduled_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

/// Vision board card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionBoardItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub note: String,
    pub image_url: Option<String>,
    pub goal_id: Option<Uuid>,
    pub pos_x: Decimal,
    pub pos_y: Decimal,
    pub width: i32,
    pub height: i32,
}

#[derive(Serialize, Deserialize)]
pub struct VisionLink {
    pub previous: Option<Uuid>,
    pub goal: Option<Uuid>,
}

/// Guided monthly reflection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyReset {
    pub id: Uuid,
    pub user_id: Uuid,
    pub month_year: String,
    pub achievements: String,
    pub challenges: String,
    pub habit_reflection: String,
    pub goal_reflection: String,
    pub financial_reflection: String,
    pub lessons: String,
    pub next_priorities: String,
    pub updated_at: DateTime<Utc>,
}

/// Aggregated "Year in Dots" summary for a calendar year.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearDot {
    pub date: NaiveDate,
    pub mood: Option<MoodLevel>,
}

/// Authentication request payloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// Public session info displayed in Settings (never contains token or hash).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: Uuid,
    pub user_agent: Option<String>,
    pub ip_hint: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub is_current: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Book {
    pub id: uuid::Uuid,
    pub title: String,
    pub author: String,
    pub pages: i32,
    pub page: i32,
    pub revision: i64,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct BalanceWeek {
    pub week: chrono::NaiveDate,
    pub ratings: [i32; 8],
    pub intention: String,
    pub revision: i64,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct BalanceLog {
    pub monday: chrono::NaiveDate,
    pub weeks: Vec<BalanceWeek>,
}
#[derive(Serialize, Deserialize)]
pub struct SearchRequest {
    pub term: String,
    pub area: String,
}
impl SearchRequest {
    pub const AREAS: [&'static str; 9] = [
        "All", "Tasks", "Projects", "Goals", "Events", "Habits", "Finances", "Books", "Journal",
    ];
}
#[derive(Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub area: String,
    pub label: String,
    pub details: String,
    pub link: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LedgerRow {
    pub date: NaiveDate,
    pub category: String,
    pub amount: Decimal,
    pub income: bool,
    pub description: String,
    pub duplicate: bool,
}
#[derive(Serialize, Deserialize)]
pub struct ImportRequest {
    pub csv: String,
    pub approved: Option<Vec<LedgerRow>>,
}

pub const HOME_SECTIONS: [&str; 14] = [
    "Tasks",
    "Habits",
    "Finances",
    "Goals",
    "Calendar",
    "Wellness",
    "Journal",
    "Insights",
    "Focus",
    "Library",
    "Content",
    "Vision",
    "Year in Dots",
    "Reset",
];
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Notebook {
    pub goals: Vec<(uuid::Uuid, String)>,
    pub projects: Vec<(uuid::Uuid, String)>,
    pub owner: uuid::Uuid,
    pub key: Option<[u8; 32]>,
    pub notes: Vec<Note>,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Note {
    pub goal_id: Option<uuid::Uuid>,
    pub project_id: Option<uuid::Uuid>,
    pub id: uuid::Uuid,
    pub title: String,
    pub body: String,
    pub collection: String,
    pub pinned: bool,
    pub favorite: bool,
    pub archived: bool,
    pub revision: i64,
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_formula_injection_is_neutralized() {
        assert_eq!(sanitize_csv_cell("Groceries"), "Groceries");
        assert_eq!(sanitize_csv_cell("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(sanitize_csv_cell("+cmd|' /C calc'"), "'+cmd|' /C calc'");
        assert_eq!(
            sanitize_csv_cell("Rent, \"June\""),
            "\"Rent, \"\"June\"\"\""
        );
    }

    #[test]
    fn currency_formatting_uses_exact_decimals() {
        let amt = Decimal::from_str_exact("1250.5").unwrap();
        assert_eq!(format_money(amt, "INR"), "₹1250.50");
        assert_eq!(format_money(amt, "USD"), "$1250.50");
        assert_eq!(format_money(Decimal::from(1500), "JPY"), "¥1500");
    }
}
