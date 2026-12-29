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

/// Accurate greeting synchronized with the centralized circadian environment engine.
/// Never returns "Good evening" at midnight or "Good morning" during the night.
pub(crate) fn time_greeting() -> &'static str {
    if let Some(env_ctx) = use_context::<crate::environment::EnvironmentContext>() {
        env_ctx.state.get_untracked().phase.greeting()
    } else {
        use chrono::Timelike;
        let now = Local::now();
        let min = (now.hour() * 60 + now.minute()) as f32;
        yearcraft_shared::environment::resolve_environment(min, None, None)
            .phase
            .greeting()
    }
}

/// Signature living Mountain Journey SVG driven by BOTH real circadian phase AND real goal progress.
#[component]
pub fn MountainJourney(
    progress: Signal<u8>,
    #[prop(default = false)] compact: bool,
) -> impl IntoView {
    let env_ctx = use_context::<crate::environment::EnvironmentContext>();
    let climber_pos = move || {
        let p = progress.get().min(100) as f32 / 100.0;
        let x = 84.0 + p * 316.0;
        let y = 148.0 - p * 104.0;
        (x, y)
    };
    let pal = move || {
        env_ctx.map(|c| c.state.get().palette).unwrap_or_else(|| {
            yearcraft_shared::environment::resolve_environment(510.0, None, None).palette
        })
    };
    let sun_cx = move || pal().celestial_x * 8.0;
    let sun_cy = move || pal().celestial_y * 1.8;
    let h = if compact { "116" } else { "196" };

    let stars: [(f32, f32, f32); 14] = [
        (72.0, 26.0, 1.3),
        (140.0, 44.0, 1.0),
        (210.0, 20.0, 1.5),
        (290.0, 38.0, 1.1),
        (356.0, 16.0, 1.2),
        (468.0, 24.0, 1.4),
        (534.0, 42.0, 1.0),
        (590.0, 18.0, 1.2),
        (652.0, 34.0, 1.6),
        (718.0, 22.0, 1.1),
        (760.0, 48.0, 1.3),
        (108.0, 62.0, 0.9),
        (430.0, 52.0, 0.9),
        (680.0, 60.0, 1.0),
    ];

    view! {
        <svg
            class="yc-mountain-svg"
            viewBox="0 0 800 180"
            width="100%"
            height=h
            preserveAspectRatio="xMidYMax slice"
            role="img"
            aria-label="Living mountain landscape reflecting time of day and goal ascent"
        >
            <defs>
                <linearGradient id="ycLivingSky" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color=move || pal().sky_top/>
                    <stop offset="100%" stop-color=move || pal().sky_bottom/>
                </linearGradient>
                <radialGradient id="ycHorizonGlow" cx="50%" cy="100%" r="70%">
                    <stop offset="0%" stop-color=move || pal().horizon_glow stop-opacity="0.65"/>
                    <stop offset="100%" stop-color=move || pal().horizon_glow stop-opacity="0"/>
                </radialGradient>
            </defs>
            // Dynamic sky + horizon glow
            <rect width="800" height="180" fill="url(#ycLivingSky)"/>
            <rect width="800" height="180" fill="url(#ycHorizonGlow)"/>

            // Subtle stars (fade in smoothly during dusk & night)
            <g opacity=move || pal().star_opacity>
                {stars.into_iter().map(|(x, y, r)| view! {
                    <circle cx=x cy=y r=r fill="#f7f6f2" fill-opacity="0.88"/>
                }).collect_view()}
            </g>

            // Dynamic sun or moon moving along the solar arc
            <circle cx=sun_cx cy=sun_cy r="26" fill=move || pal().sun_color fill-opacity="0.24"/>
            <circle cx=sun_cx cy=sun_cy r="14" fill=move || pal().sun_color fill-opacity="0.88"/>

            // Distant contour ridge
            <path d="M0,180 L0,126 Q110,92 215,120 T470,96 T710,118 L800,104 L800,180 Z" fill=move || pal().mountain_far/>

            // Valley mist band (prominent during Dawn & Morning)
            <ellipse cx="260" cy="138" rx="220" ry="22" fill="#f7f6f2" opacity=move || pal().mist_opacity * 0.45/>
            <ellipse cx="590" cy="144" rx="200" ry="18" fill="#f7f6f2" opacity=move || pal().mist_opacity * 0.38/>

            // Mid ridge
            <path d="M0,180 L140,116 L270,136 L400,44 L540,124 L670,96 L800,138 L800,180 Z" fill=move || pal().mountain_mid fill-opacity="0.82"/>

            // Main peak + shaded eastern face
            <polygon points="56,180 400,42 720,180" fill=move || pal().mountain_near/>
            <polygon points="400,42 720,180 432,180" fill=move || pal().mountain_shade fill-opacity="0.48"/>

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
