//! Pure circadian environment engine & astronomical solar-position calculations.
//! Zero DOM/JS dependencies — runs identically on SSR, WASM hydration, and unit tests.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Six natural phases of the solar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentPhase {
    Dawn,
    Morning,
    Midday,
    Afternoon,
    Sunset,
    Night,
}

impl EnvironmentPhase {
    pub const ALL: [EnvironmentPhase; 6] = [
        EnvironmentPhase::Dawn,
        EnvironmentPhase::Morning,
        EnvironmentPhase::Midday,
        EnvironmentPhase::Afternoon,
        EnvironmentPhase::Sunset,
        EnvironmentPhase::Night,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            EnvironmentPhase::Dawn => "dawn",
            EnvironmentPhase::Morning => "morning",
            EnvironmentPhase::Midday => "midday",
            EnvironmentPhase::Afternoon => "afternoon",
            EnvironmentPhase::Sunset => "sunset",
            EnvironmentPhase::Night => "night",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            EnvironmentPhase::Dawn => "Dawn",
            EnvironmentPhase::Morning => "Morning",
            EnvironmentPhase::Midday => "Midday",
            EnvironmentPhase::Afternoon => "Afternoon",
            EnvironmentPhase::Sunset => "Sunset",
            EnvironmentPhase::Night => "Night",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dawn" => Some(EnvironmentPhase::Dawn),
            "morning" => Some(EnvironmentPhase::Morning),
            "midday" => Some(EnvironmentPhase::Midday),
            "afternoon" => Some(EnvironmentPhase::Afternoon),
            "sunset" => Some(EnvironmentPhase::Sunset),
            "night" => Some(EnvironmentPhase::Night),
            _ => None,
        }
    }

    /// Contextually accurate greeting synchronized with the environmental phase.
    /// Never returns "Good evening" at midnight or "Good morning" during the night.
    pub fn greeting(&self) -> &'static str {
        match self {
            EnvironmentPhase::Dawn => "Early light",
            EnvironmentPhase::Morning => "Good morning",
            EnvironmentPhase::Midday => "Good afternoon",
            EnvironmentPhase::Afternoon => "Good afternoon",
            EnvironmentPhase::Sunset => "Good evening",
            EnvironmentPhase::Night => "Quiet night",
        }
    }

    pub fn is_dark(&self) -> bool {
        matches!(self, EnvironmentPhase::Night)
    }

    /// Representative minute of day used for fixed-scene previews and interpolation anchors.
    pub fn anchor_minute(&self) -> f32 {
        match self {
            EnvironmentPhase::Night => 60.0,      // 01:00
            EnvironmentPhase::Dawn => 360.0,      // 06:00
            EnvironmentPhase::Morning => 510.0,   // 08:30
            EnvironmentPhase::Midday => 750.0,    // 12:30
            EnvironmentPhase::Afternoon => 990.0, // 16:30
            EnvironmentPhase::Sunset => 1110.0,   // 18:30
        }
    }
}

/// RGB triple for smooth color interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn lerp(self, other: Rgb, t: f32) -> Rgb {
        let k = t.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * k).round() as u8 };
        Rgb(
            ch(self.0, other.0),
            ch(self.1, other.1),
            ch(self.2, other.2),
        )
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// Interpolated semantic color palette for a single instant of the day.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentPalette {
    pub sky_top: String,
    pub sky_bottom: String,
    pub horizon_glow: String,
    pub bg: String,
    pub rail: String,
    pub surface: String,
    pub surface_subtle: String,
    pub border: String,
    pub ink: String,
    pub ink_secondary: String,
    pub mountain_far: String,
    pub mountain_mid: String,
    pub mountain_near: String,
    pub mountain_shade: String,
    pub sun_color: String,
    pub star_opacity: f32,
    pub mist_opacity: f32,
    pub celestial_x: f32,
    pub celestial_y: f32,
    pub is_dark: bool,
}

#[derive(Debug, Clone, Copy)]
struct PhaseAnchor {
    sky_top: Rgb,
    sky_bottom: Rgb,
    horizon_glow: Rgb,
    bg: Rgb,
    rail: Rgb,
    surface: Rgb,
    surface_subtle: Rgb,
    border: Rgb,
    ink: Rgb,
    ink_secondary: Rgb,
    mountain_far: Rgb,
    mountain_mid: Rgb,
    mountain_near: Rgb,
    mountain_shade: Rgb,
    sun_color: Rgb,
    star_opacity: f32,
    mist_opacity: f32,
    is_dark: bool,
}

fn anchor_for(phase: EnvironmentPhase) -> PhaseAnchor {
    match phase {
        EnvironmentPhase::Dawn => PhaseAnchor {
            sky_top: Rgb(164, 174, 194),
            sky_bottom: Rgb(238, 224, 212),
            horizon_glow: Rgb(242, 198, 168),
            bg: Rgb(244, 240, 236),
            rail: Rgb(237, 233, 228),
            surface: Rgb(253, 252, 250),
            surface_subtle: Rgb(240, 236, 231),
            border: Rgb(224, 218, 210),
            ink: Rgb(33, 33, 30),
            ink_secondary: Rgb(88, 86, 80),
            mountain_far: Rgb(171, 178, 191),
            mountain_mid: Rgb(118, 134, 140),
            mountain_near: Rgb(62, 92, 82),
            mountain_shade: Rgb(37, 56, 50),
            sun_color: Rgb(244, 196, 152),
            star_opacity: 0.16,
            mist_opacity: 0.65,
            is_dark: false,
        },
        EnvironmentPhase::Morning => PhaseAnchor {
            sky_top: Rgb(216, 228, 232),
            sky_bottom: Rgb(247, 244, 236),
            horizon_glow: Rgb(244, 226, 194),
            bg: Rgb(247, 246, 242),
            rail: Rgb(241, 239, 234),
            surface: Rgb(255, 255, 255),
            surface_subtle: Rgb(244, 242, 237),
            border: Rgb(229, 225, 216),
            ink: Rgb(31, 31, 28),
            ink_secondary: Rgb(88, 87, 81),
            mountain_far: Rgb(196, 202, 196),
            mountain_mid: Rgb(122, 150, 136),
            mountain_near: Rgb(56, 102, 79),
            mountain_shade: Rgb(32, 64, 48),
            sun_color: Rgb(238, 194, 120),
            star_opacity: 0.0,
            mist_opacity: 0.35,
            is_dark: false,
        },
        EnvironmentPhase::Midday => PhaseAnchor {
            sky_top: Rgb(210, 224, 228),
            sky_bottom: Rgb(245, 244, 238),
            horizon_glow: Rgb(238, 240, 234),
            bg: Rgb(248, 247, 244),
            rail: Rgb(242, 241, 237),
            surface: Rgb(255, 255, 255),
            surface_subtle: Rgb(243, 242, 238),
            border: Rgb(227, 224, 216),
            ink: Rgb(28, 28, 25),
            ink_secondary: Rgb(86, 85, 79),
            mountain_far: Rgb(192, 199, 194),
            mountain_mid: Rgb(114, 144, 130),
            mountain_near: Rgb(49, 96, 72),
            mountain_shade: Rgb(28, 59, 43),
            sun_color: Rgb(234, 198, 128),
            star_opacity: 0.0,
            mist_opacity: 0.14,
            is_dark: false,
        },
        EnvironmentPhase::Afternoon => PhaseAnchor {
            sky_top: Rgb(220, 224, 216),
            sky_bottom: Rgb(244, 236, 222),
            horizon_glow: Rgb(240, 214, 174),
            bg: Rgb(246, 243, 236),
            rail: Rgb(239, 235, 227),
            surface: Rgb(254, 253, 250),
            surface_subtle: Rgb(241, 237, 228),
            border: Rgb(224, 218, 206),
            ink: Rgb(32, 30, 26),
            ink_secondary: Rgb(92, 86, 76),
            mountain_far: Rgb(194, 190, 178),
            mountain_mid: Rgb(124, 138, 118),
            mountain_near: Rgb(54, 92, 70),
            mountain_shade: Rgb(31, 56, 42),
            sun_color: Rgb(230, 174, 102),
            star_opacity: 0.0,
            mist_opacity: 0.2,
            is_dark: false,
        },
        EnvironmentPhase::Sunset => PhaseAnchor {
            sky_top: Rgb(118, 116, 134),
            sky_bottom: Rgb(228, 174, 142),
            horizon_glow: Rgb(238, 152, 104),
            bg: Rgb(238, 230, 222),
            rail: Rgb(230, 222, 213),
            surface: Rgb(250, 246, 241),
            surface_subtle: Rgb(234, 226, 217),
            border: Rgb(214, 202, 190),
            ink: Rgb(36, 30, 27),
            ink_secondary: Rgb(96, 82, 74),
            mountain_far: Rgb(148, 130, 132),
            mountain_mid: Rgb(98, 92, 92),
            mountain_near: Rgb(58, 70, 62),
            mountain_shade: Rgb(34, 42, 38),
            sun_color: Rgb(234, 132, 84),
            star_opacity: 0.28,
            mist_opacity: 0.34,
            is_dark: false,
        },
        EnvironmentPhase::Night => PhaseAnchor {
            sky_top: Rgb(16, 20, 22),
            sky_bottom: Rgb(34, 42, 42),
            horizon_glow: Rgb(62, 76, 72),
            bg: Rgb(18, 18, 16),
            rail: Rgb(23, 23, 20),
            surface: Rgb(28, 28, 24),
            surface_subtle: Rgb(35, 35, 30),
            border: Rgb(44, 43, 37),
            ink: Rgb(241, 239, 233),
            ink_secondary: Rgb(181, 178, 168),
            mountain_far: Rgb(46, 56, 54),
            mountain_mid: Rgb(36, 48, 44),
            mountain_near: Rgb(28, 42, 36),
            mountain_shade: Rgb(16, 24, 20),
            sun_color: Rgb(232, 230, 214), // soft moonlight
            star_opacity: 0.9,
            mist_opacity: 0.12,
            is_dark: true,
        },
    }
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Real local solar times in minutes since midnight (`0.0..1440.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolarTimes {
    pub sunrise_min: f64,
    pub solar_noon_min: f64,
    pub sunset_min: f64,
}

impl Default for SolarTimes {
    fn default() -> Self {
        Self {
            sunrise_min: 390.0,    // 06:30
            solar_noon_min: 750.0, // 12:30
            sunset_min: 1110.0,    // 18:30
        }
    }
}

/// Calculate approximate local sunrise, solar noon, and sunset (NOAA equation).
/// `day_of_year`: `1..=366`, `latitude_deg`: `-66.0..=66.0`, `longitude_deg`: `-180..=180`, `utc_offset_hours`: e.g. `5.5` for IST.
pub fn calculate_solar_times(
    day_of_year: u32,
    latitude_deg: f64,
    longitude_deg: f64,
    utc_offset_hours: f64,
) -> SolarTimes {
    let lat = latitude_deg.clamp(-65.0, 65.0);
    let gamma = 2.0 * PI / 365.0 * (day_of_year.clamp(1, 366) as f64 - 1.0);

    // Equation of time (minutes)
    let eq_time = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());

    // Solar declination (radians)
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();

    let lat_rad = lat.to_radians();
    let zenith_rad = 90.833_f64.to_radians();
    let cos_ha = (zenith_rad.cos() / (lat_rad.cos() * decl.cos()) - lat_rad.tan() * decl.tan())
        .clamp(-1.0, 1.0);
    let ha_deg = cos_ha.acos().to_degrees();

    let solar_noon =
        (720.0 - 4.0 * longitude_deg - eq_time + utc_offset_hours * 60.0).rem_euclid(1440.0);
    let half_day = ha_deg * 4.0;
    let sunrise = (solar_noon - half_day).rem_euclid(1440.0);
    let sunset = (solar_noon + half_day).rem_euclid(1440.0);

    SolarTimes {
        sunrise_min: sunrise,
        solar_noon_min: solar_noon,
        sunset_min: sunset,
    }
}

/// Complete resolved circadian environment snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentState {
    pub phase: EnvironmentPhase,
    pub palette: EnvironmentPalette,
}

fn interpolate_anchors(
    a: PhaseAnchor,
    b: PhaseAnchor,
    t: f32,
    cx: f32,
    cy: f32,
) -> EnvironmentPalette {
    let k = t.clamp(0.0, 1.0);
    EnvironmentPalette {
        sky_top: a.sky_top.lerp(b.sky_top, k).to_hex(),
        sky_bottom: a.sky_bottom.lerp(b.sky_bottom, k).to_hex(),
        horizon_glow: a.horizon_glow.lerp(b.horizon_glow, k).to_hex(),
        bg: a.bg.lerp(b.bg, k).to_hex(),
        rail: a.rail.lerp(b.rail, k).to_hex(),
        surface: a.surface.lerp(b.surface, k).to_hex(),
        surface_subtle: a.surface_subtle.lerp(b.surface_subtle, k).to_hex(),
        border: a.border.lerp(b.border, k).to_hex(),
        ink: a.ink.lerp(b.ink, k).to_hex(),
        ink_secondary: a.ink_secondary.lerp(b.ink_secondary, k).to_hex(),
        mountain_far: a.mountain_far.lerp(b.mountain_far, k).to_hex(),
        mountain_mid: a.mountain_mid.lerp(b.mountain_mid, k).to_hex(),
        mountain_near: a.mountain_near.lerp(b.mountain_near, k).to_hex(),
        mountain_shade: a.mountain_shade.lerp(b.mountain_shade, k).to_hex(),
        sun_color: a.sun_color.lerp(b.sun_color, k).to_hex(),
        star_opacity: lerp_f32(a.star_opacity, b.star_opacity, k),
        mist_opacity: lerp_f32(a.mist_opacity, b.mist_opacity, k),
        celestial_x: cx,
        celestial_y: cy,
        is_dark: if k < 0.5 { a.is_dark } else { b.is_dark },
    }
}

/// Resolve the continuous environmental phase and palette from local minute of day (`0..1440`).
/// Pass `fixed_phase: Some(...)` to preview or lock any of the six scenes.
pub fn resolve_environment(
    minute_of_day: f32,
    solar: Option<SolarTimes>,
    fixed_phase: Option<EnvironmentPhase>,
) -> EnvironmentState {
    if let Some(p) = fixed_phase {
        let a = anchor_for(p);
        let (cx, cy) = match p {
            EnvironmentPhase::Dawn => (18.0, 74.0),
            EnvironmentPhase::Morning => (32.0, 48.0),
            EnvironmentPhase::Midday => (52.0, 26.0),
            EnvironmentPhase::Afternoon => (72.0, 42.0),
            EnvironmentPhase::Sunset => (84.0, 72.0),
            EnvironmentPhase::Night => (74.0, 28.0),
        };
        return EnvironmentState {
            phase: p,
            palette: interpolate_anchors(a, a, 0.0, cx, cy),
        };
    }

    let s = solar.unwrap_or_default();
    let sr = s.sunrise_min as f32;
    let noon = s.solar_noon_min as f32;
    let ss = s.sunset_min as f32;
    let m = minute_of_day.rem_euclid(1440.0);

    let dawn_start = (sr - 60.0).max(0.0);
    let morning_start = sr + 20.0;
    let midday_start = (sr + noon) * 0.5 + 30.0;
    let afternoon_start = noon + 90.0;
    let sunset_start = (ss - 45.0).max(afternoon_start);
    let night_start = (ss + 40.0).min(1439.0);

    // Smooth celestial arc across daytime (sun) or nighttime (moon).
    let (cx, cy) = if m >= sr && m <= ss && ss > sr {
        let frac = ((m - sr) / (ss - sr)).clamp(0.0, 1.0);
        let x = 14.0 + frac * 72.0;
        let y = 76.0 - (frac * std::f32::consts::PI).sin() * 50.0;
        (x, y)
    } else {
        let night_len = (1440.0 - ss) + sr;
        let elapsed = if m > ss { m - ss } else { (1440.0 - ss) + m };
        let frac = (elapsed / night_len.max(1.0)).clamp(0.0, 1.0);
        let x = 22.0 + frac * 56.0;
        let y = 60.0 - (frac * std::f32::consts::PI).sin() * 34.0;
        (x, y)
    };

    let (phase, palette) = if m >= dawn_start && m < morning_start {
        let t = (m - dawn_start) / (morning_start - dawn_start).max(1.0);
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Night),
            anchor_for(EnvironmentPhase::Dawn),
            t,
            cx,
            cy,
        );
        (EnvironmentPhase::Dawn, pal)
    } else if m >= morning_start && m < midday_start {
        let t = (m - morning_start) / (midday_start - morning_start).max(1.0);
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Dawn),
            anchor_for(EnvironmentPhase::Morning),
            t.min(1.0),
            cx,
            cy,
        );
        (EnvironmentPhase::Morning, pal)
    } else if m >= midday_start && m < afternoon_start {
        let t = (m - midday_start) / (afternoon_start - midday_start).max(1.0);
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Morning),
            anchor_for(EnvironmentPhase::Midday),
            t,
            cx,
            cy,
        );
        (EnvironmentPhase::Midday, pal)
    } else if m >= afternoon_start && m < sunset_start {
        let t = (m - afternoon_start) / (sunset_start - afternoon_start).max(1.0);
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Midday),
            anchor_for(EnvironmentPhase::Afternoon),
            t,
            cx,
            cy,
        );
        (EnvironmentPhase::Afternoon, pal)
    } else if m >= sunset_start && m < night_start {
        let t = (m - sunset_start) / (night_start - sunset_start).max(1.0);
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Afternoon),
            anchor_for(EnvironmentPhase::Sunset),
            t,
            cx,
            cy,
        );
        (EnvironmentPhase::Sunset, pal)
    } else {
        let pal = interpolate_anchors(
            anchor_for(EnvironmentPhase::Night),
            anchor_for(EnvironmentPhase::Night),
            0.0,
            cx,
            cy,
        );
        (EnvironmentPhase::Night, pal)
    };

    EnvironmentState { phase, palette }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_phases_resolve_correctly_with_synchronized_greetings() {
        let cases = [
            (60.0, EnvironmentPhase::Night, "Quiet night"),
            (360.0, EnvironmentPhase::Dawn, "Early light"),
            (510.0, EnvironmentPhase::Morning, "Good morning"),
            (750.0, EnvironmentPhase::Midday, "Good afternoon"),
            (990.0, EnvironmentPhase::Afternoon, "Good afternoon"),
            (1110.0, EnvironmentPhase::Sunset, "Good evening"),
            (1380.0, EnvironmentPhase::Night, "Quiet night"),
        ];
        for (min, expected_phase, expected_greeting) in cases {
            let state = resolve_environment(min, None, None);
            assert_eq!(state.phase, expected_phase, "minute {min}");
            assert_eq!(state.phase.greeting(), expected_greeting);
        }
    }

    #[test]
    fn midnight_is_always_night_never_evening_or_morning() {
        for min in [0.0, 1.0, 15.0, 1439.0] {
            let state = resolve_environment(min, None, None);
            assert_eq!(state.phase, EnvironmentPhase::Night);
            assert!(state.palette.is_dark);
            assert_ne!(state.phase.greeting(), "Good evening");
            assert_ne!(state.phase.greeting(), "Good morning");
        }
    }

    #[test]
    fn seasonal_solar_times_shift_between_solstices() {
        // London (51.5074 N, -0.1278 E): summer days are far longer than winter days.
        let june = calculate_solar_times(172, 51.5074, -0.1278, 1.0);
        let dec = calculate_solar_times(355, 51.5074, -0.1278, 0.0);
        let june_len = june.sunset_min - june.sunrise_min;
        let dec_len = dec.sunset_min - dec.sunrise_min;
        assert!(
            june_len > 900.0,
            "expected >15h daylight in June, got {june_len}"
        );
        assert!(
            dec_len < 520.0,
            "expected <8.7h daylight in Dec, got {dec_len}"
        );
    }

    #[test]
    fn fixed_phase_override_works() {
        let state = resolve_environment(60.0, None, Some(EnvironmentPhase::Sunset));
        assert_eq!(state.phase, EnvironmentPhase::Sunset);
        assert!(!state.palette.is_dark);
    }

    #[test]
    fn rgb_interpolation_midpoint_is_accurate() {
        let mid = Rgb(0, 100, 200).lerp(Rgb(100, 200, 240), 0.5);
        assert_eq!(mid, Rgb(50, 150, 220));
        assert_eq!(mid.to_hex(), "#3296dc");
    }
}
