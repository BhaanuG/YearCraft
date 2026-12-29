//! Shared domain models, DTOs, and validation for YearCraft.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Five-option mood scale matching the annual "Year in Dots" visualization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoodLevel {
    Radiant,
    Good,
    Okay,
    Low,
    Rough,
}

/// User-level preferences collected during onboarding and editable in Settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub user_id: Uuid,
    pub display_name: String,
    pub year_word: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub theme_mode: String,
    pub reduced_motion: bool,
    pub timezone: String,
}

/// A daily task item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub completed: bool,
    pub due_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

/// A financial transaction using exact decimal arithmetic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTransaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub amount: Decimal,
    pub category: String,
    pub is_income: bool,
    pub note: Option<String>,
    pub occurred_on: NaiveDate,
}
