//! Modular YearCraft pages — one dedicated file per route/page.

pub mod calendar;
pub mod content;
pub mod finances;
pub mod goal_detail;
pub mod goals;
pub mod health;
pub mod home;
pub mod monthly_reset;
pub mod settings;
pub mod signin;
pub mod signup;
pub mod today;
pub mod vision_board;
pub mod year_in_dots;

pub use calendar::CalendarPage;
pub use content::ContentPage;
pub use finances::FinancesPage;
pub use goal_detail::GoalDetailPage;
pub use goals::GoalsPage;
pub use health::HealthPage;
pub use home::HomePage;
pub use monthly_reset::MonthlyResetPage;
pub use settings::SettingsPage;
pub use signin::SignInPage;
pub use signup::SignUpPage;
pub use today::TodayPage;
pub use vision_board::VisionBoardPage;
pub use year_in_dots::YearInDotsPage;

use chrono::{Local, NaiveDate};
use leptos::prelude::*;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize)]
pub(crate) struct ToggleCompletedBody {
    pub(crate) completed: bool,
}

#[derive(Serialize)]
pub(crate) struct CreateMealBody {
    pub(crate) logged_on: NaiveDate,
    pub(crate) meal_type: String,
    pub(crate) description: String,
}

#[derive(Serialize)]
pub(crate) struct CheckedBody {
    pub(crate) checked: bool,
}

#[derive(Serialize)]
pub(crate) struct UpsertSavingsBody {
    pub(crate) title: Option<String>,
    pub(crate) target_amount: Decimal,
}

#[derive(Serialize)]
pub(crate) struct CreateContentBody {
    pub(crate) title: String,
    pub(crate) platform: String,
    pub(crate) status: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct StatusBody {
    pub(crate) status: String,
}

#[derive(Serialize)]
pub(crate) struct CreateVisionBody {
    pub(crate) title: String,
    pub(crate) note: String,
    pub(crate) image_url: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct UpsertMonthlyResetBody {
    pub(crate) month_year: String,
    pub(crate) achievements: String,
    pub(crate) challenges: String,
    pub(crate) lessons: String,
    pub(crate) next_priorities: String,
}

#[derive(Serialize)]
pub(crate) struct UpdatePrefsBody {
    pub(crate) display_name: String,
    pub(crate) year_word: String,
    pub(crate) primary_color: String,
    pub(crate) secondary_color: String,
    pub(crate) theme_mode: String,
    pub(crate) scene_preference: Option<String>,
    pub(crate) reduced_motion: bool,
    pub(crate) onboarding_completed: Option<bool>,
}

#[derive(Deserialize)]
pub(crate) struct CreatedId {
    #[allow(dead_code)]
    pub(crate) id: Uuid,
}

#[derive(Deserialize)]
pub(crate) struct AuthMePayload {
    pub(crate) user_id: Uuid,
    pub(crate) preferences: yearcraft_shared::UserPreferences,
}

#[derive(Deserialize)]
pub(crate) struct AuthDone {
    #[allow(dead_code)]
    pub(crate) user_id: Option<Uuid>,
}

pub(crate) fn today_naive() -> NaiveDate {
    Local::now().date_naive()
}

pub(crate) fn time_greeting() -> &'static str {
    let hour = Local::now()
        .format("%H")
        .to_string()
        .parse::<u32>()
        .unwrap_or(9);
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}
/// Refined editorial topographical mountain journey (SVG ink-and-paper illustration).
#[component]
pub fn MountainJourney(
    progress: Signal<u8>,
    #[prop(default = false)] compact: bool,
) -> impl IntoView {
    let climber_pos = move || {
        let p = progress.get().min(100) as f32 / 100.0;
        let x = 84.0 + p * 316.0;
        let y = 148.0 - p * 104.0;
        (x, y)
    };
    let h = if compact { "108" } else { "190" };

    view! {
        <svg
            class="yc-mountain-svg"
            viewBox="0 0 800 180"
            width="100%"
            height=h
            preserveAspectRatio="xMidYMax slice"
            role="img"
            aria-label="Annual goal ascent progress"
        >
            <defs>
                <linearGradient id="ycPaperSky" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#eceae2"/>
                    <stop offset="100%" stop-color="#f7f6f2"/>
                </linearGradient>
                <linearGradient id="ycRidgeFar" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#c9c6b9"/>
                    <stop offset="100%" stop-color="#e7e4da"/>
                </linearGradient>
                <linearGradient id="ycRidgeMain" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#3e6b54"/>
                    <stop offset="100%" stop-color="#264a38"/>
                </linearGradient>
                <linearGradient id="ycRidgeMist" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#6c8f7b" stop-opacity="0.72"/>
                    <stop offset="100%" stop-color="#d5ded8" stop-opacity="0.25"/>
                </linearGradient>
            </defs>
            <rect width="800" height="180" fill="url(#ycPaperSky)"/>
            // Quiet sun disc
            <circle cx="645" cy="52" r="24" fill="#d9a566" fill-opacity="0.28"/>
            <circle cx="645" cy="52" r="14" fill="#d9a566" fill-opacity="0.48"/>
            // Distant contour ridge
            <path d="M0,180 L0,126 Q110,92 215,120 T470,96 T710,118 L800,104 L800,180 Z" fill="url(#ycRidgeFar)"/>
            // Mid ridge
            <path d="M0,180 L140,116 L270,136 L400,44 L540,124 L670,96 L800,138 L800,180 Z" fill="url(#ycRidgeMist)"/>
            // Main peak
            <polygon points="56,180 400,42 720,180" fill="url(#ycRidgeMain)"/>
            // Shaded eastern face
            <polygon points="400,42 720,180 432,180" fill="#1b3428" fill-opacity="0.32"/>
            // Crisp snow cap
            <polygon points="354,61 400,42 448,63 422,70 400,58 378,70" fill="#f7f6f2" fill-opacity="0.92"/>
            // Contour lines for editorial texture
            <path d="M190,156 Q290,130 390,148" fill="none" stroke="#f7f6f2" stroke-opacity="0.16" stroke-width="1"/>
            <path d="M235,128 Q325,104 415,122" fill="none" stroke="#f7f6f2" stroke-opacity="0.16" stroke-width="1"/>
            // Climbing trail
            <path d="M84,148 Q200,122 278,96 T400,44" fill="none" stroke="#f7f6f2" stroke-width="2" stroke-dasharray="4 6" stroke-linecap="round" stroke-opacity="0.88"/>
            // Summit pennant
            <line x1="400" y1="42" x2="400" y2="20" stroke="#1f1f1c" stroke-width="1.8"/>
            <polygon points="400,20 420,26 400,32" fill="#b4533c"/>
            // Climber marker
            <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="11" fill="#f7f6f2" fill-opacity="0.35"/>
            <circle cx=move || climber_pos().0 cy=move || climber_pos().1 r="6.5" fill="#b4533c" stroke="#f7f6f2" stroke-width="2.5"/>
        </svg>
    }
}
