//! Pure Rust Wellness Intelligence, Reminder Scheduler & Companion Animation State Machine.
//! Zero DOM/JS dependencies — runs identically on SSR, WASM, desktop companion, and tests.

use serde::{Deserialize, Serialize};

/// All 16+ animation states for YearCraft's original Sprout companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionState {
    Idle,
    Walking,
    Waving,
    Sitting,
    Sleeping,
    WakingUp,
    DrinkingWater,
    Stretching,
    Breathing,
    EyeRest,
    MoodCheck,
    Thinking,
    Encouragement,
    Celebrating,
    GentleReminder,
    Entering,
    Leaving,
}

impl CompanionState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walking => "walking",
            Self::Waving => "waving",
            Self::Sitting => "sitting",
            Self::Sleeping => "sleeping",
            Self::WakingUp => "waking_up",
            Self::DrinkingWater => "drinking_water",
            Self::Stretching => "stretching",
            Self::Breathing => "breathing",
            Self::EyeRest => "eye_rest",
            Self::MoodCheck => "mood_check",
            Self::Thinking => "thinking",
            Self::Encouragement => "encouragement",
            Self::Celebrating => "celebrating",
            Self::GentleReminder => "gentle_reminder",
            Self::Entering => "entering",
            Self::Leaving => "leaving",
        }
    }
}

/// Supported proactive wellness reminder categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WellnessReminderKind {
    Hydration,
    Stretch,
    EyeRest,
    MoodCheck,
    Breathing,
    Bedtime,
    WakeUp,
    Meal,
}

impl WellnessReminderKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Hydration => "Hydration",
            Self::Stretch => "Stretch Break",
            Self::EyeRest => "Eye Rest (20-20-20)",
            Self::MoodCheck => "Mood Check-In",
            Self::Breathing => "Breathing Pause",
            Self::Bedtime => "Wind Down",
            Self::WakeUp => "Morning Check-In",
            Self::Meal => "Meal Reminder",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::Hydration => "Did you drink a glass of water?",
            Self::Stretch => "Take 30 seconds to stand up and roll your shoulders.",
            Self::EyeRest => "Look 20 feet away for 20 seconds to rest your eyes.",
            Self::MoodCheck => "Quick pause — how are you feeling right now?",
            Self::Breathing => "Try three slow breaths: inhale 4s, exhale 6s.",
            Self::Bedtime => "Your quiet hours are starting — time to wind down.",
            Self::WakeUp => "Good morning! Start the day with a glass of water.",
            Self::Meal => "Have you taken a nourishing meal break?",
        }
    }

    pub fn companion_state(&self) -> CompanionState {
        match self {
            Self::Hydration => CompanionState::DrinkingWater,
            Self::Stretch => CompanionState::Stretching,
            Self::EyeRest => CompanionState::EyeRest,
            Self::MoodCheck => CompanionState::MoodCheck,
            Self::Breathing => CompanionState::Breathing,
            Self::Bedtime => CompanionState::Sleeping,
            Self::WakeUp => CompanionState::WakingUp,
            Self::Meal => CompanionState::GentleReminder,
        }
    }
}

/// User-configurable wellness reminder schedule & quiet hours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WellnessSchedulePrefs {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub quiet_start_hour: u8,
    pub quiet_end_hour: u8,
    pub hydration_enabled: bool,
    pub stretch_enabled: bool,
    pub eye_rest_enabled: bool,
    pub mood_enabled: bool,
    pub breathing_enabled: bool,
    pub muted_until_unix: Option<i64>,
}

impl Default for WellnessSchedulePrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: 30,
            quiet_start_hour: 22,
            quiet_end_hour: 7,
            hydration_enabled: true,
            stretch_enabled: true,
            eye_rest_enabled: true,
            mood_enabled: true,
            breathing_enabled: true,
            muted_until_unix: None,
        }
    }
}

/// True when `local_hour` (`0..=23`) falls inside quiet hours (supports midnight wrap like 22 → 7).
pub fn is_quiet_hour(local_hour: u8, start_hour: u8, end_hour: u8) -> bool {
    let h = local_hour % 24;
    let s = start_hour % 24;
    let e = end_hour % 24;
    if s == e {
        return false;
    }
    if s < e {
        h >= s && h < e
    } else {
        h >= s || h < e
    }
}

/// Deterministic, explainable selection of the next wellness reminder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledWellnessPrompt {
    pub kind: WellnessReminderKind,
    pub companion_state: CompanionState,
    pub message: String,
    pub reason: String,
}

/// Pick the next appropriate reminder without nagging during quiet hours or after goal completion.
pub fn select_next_wellness_prompt(
    local_hour: u8,
    now_unix: i64,
    rotation_index: usize,
    prefs: &WellnessSchedulePrefs,
    water_today: i16,
    water_target: i16,
) -> Option<ScheduledWellnessPrompt> {
    if !prefs.enabled {
        return None;
    }
    if let Some(until) = prefs.muted_until_unix {
        if now_unix < until {
            return None;
        }
    }
    if is_quiet_hour(local_hour, prefs.quiet_start_hour, prefs.quiet_end_hour) {
        return None;
    }

    let mut pool = Vec::new();
    if prefs.hydration_enabled && water_today < water_target.max(1) {
        pool.push((
            WellnessReminderKind::Hydration,
            format!("Hydration progress is {water_today}/{water_target} glasses today."),
        ));
    }
    if prefs.stretch_enabled {
        pool.push((
            WellnessReminderKind::Stretch,
            "Scheduled gentle movement break outside quiet hours.".to_string(),
        ));
    }
    if prefs.eye_rest_enabled {
        pool.push((
            WellnessReminderKind::EyeRest,
            "20-20-20 screen break to reduce eye strain.".to_string(),
        ));
    }
    if prefs.mood_enabled {
        pool.push((
            WellnessReminderKind::MoodCheck,
            "Periodic emotional awareness check-in.".to_string(),
        ));
    }
    if prefs.breathing_enabled {
        pool.push((
            WellnessReminderKind::Breathing,
            "Brief nervous-system reset breathing cue.".to_string(),
        ));
    }

    if pool.is_empty() {
        return None;
    }
    let (kind, reason) = pool[rotation_index % pool.len()].clone();
    Some(ScheduledWellnessPrompt {
        kind,
        companion_state: kind.companion_state(),
        message: kind.message().to_string(),
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_handle_midnight_wrap() {
        // 22:00 -> 07:00
        assert!(is_quiet_hour(22, 22, 7));
        assert!(is_quiet_hour(23, 22, 7));
        assert!(is_quiet_hour(0, 22, 7));
        assert!(is_quiet_hour(6, 22, 7));
        assert!(!is_quiet_hour(7, 22, 7));
        assert!(!is_quiet_hour(14, 22, 7));
        assert!(!is_quiet_hour(21, 22, 7));
    }

    #[test]
    fn suppresses_reminders_during_quiet_hours_and_mute() {
        let prefs = WellnessSchedulePrefs::default();
        assert!(select_next_wellness_prompt(23, 1000, 0, &prefs, 2, 8).is_none());

        let mut muted = prefs.clone();
        muted.muted_until_unix = Some(2000);
        assert!(select_next_wellness_prompt(12, 1000, 0, &muted, 2, 8).is_none());
        assert!(select_next_wellness_prompt(12, 2500, 0, &muted, 2, 8).is_some());
    }

    #[test]
    fn skips_hydration_once_daily_goal_is_met() {
        let prefs = WellnessSchedulePrefs {
            stretch_enabled: false,
            eye_rest_enabled: false,
            mood_enabled: false,
            breathing_enabled: false,
            ..WellnessSchedulePrefs::default()
        };
        assert!(select_next_wellness_prompt(11, 1000, 0, &prefs, 4, 8).is_some());
        assert!(select_next_wellness_prompt(11, 1000, 0, &prefs, 8, 8).is_none());
    }
}
