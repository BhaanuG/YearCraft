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
    /// Never returns "Good Evening" at midnight or "Good Morning" during the night.
    pub fn greeting(&self) -> &'static str {
        match self {
            EnvironmentPhase::Dawn => "Good Morning",
            EnvironmentPhase::Morning => "Good Morning",
            EnvironmentPhase::Midday => "Good Afternoon",
            EnvironmentPhase::Afternoon => "Good Afternoon",
            EnvironmentPhase::Sunset => "Good Evening",
            EnvironmentPhase::Night => "Quiet Night",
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
            sky_top: Rgb(178, 168, 210),
            sky_bottom: Rgb(245, 206, 186),
            horizon_glow: Rgb(250, 186, 148),
            bg: Rgb(244, 236, 238),
            rail: Rgb(236, 228, 234),
            surface: Rgb(253, 250, 251),
            surface_subtle: Rgb(238, 230, 234),
            border: Rgb(220, 208, 214),
            ink: Rgb(33, 30, 34),
            ink_secondary: Rgb(92, 84, 92),
            mountain_far: Rgb(172, 164, 190),
            mountain_mid: Rgb(122, 126, 148),
            mountain_near: Rgb(66, 86, 88),
            mountain_shade: Rgb(38, 50, 54),
            sun_color: Rgb(248, 182, 138),
            star_opacity: 0.22,
            mist_opacity: 0.62,
            is_dark: false,
        },
        EnvironmentPhase::Morning => PhaseAnchor {
            sky_top: Rgb(158, 206, 238),
            sky_bottom: Rgb(226, 240, 246),
            horizon_glow: Rgb(248, 232, 186),
            bg: Rgb(240, 246, 248),
            rail: Rgb(232, 241, 245),
            surface: Rgb(252, 254, 255),
            surface_subtle: Rgb(234, 242, 246),
            border: Rgb(210, 224, 230),
            ink: Rgb(28, 32, 34),
            ink_secondary: Rgb(80, 92, 98),
            mountain_far: Rgb(172, 196, 206),
            mountain_mid: Rgb(110, 148, 144),
            mountain_near: Rgb(52, 102, 84),
            mountain_shade: Rgb(30, 64, 52),
            sun_color: Rgb(244, 204, 124),
            star_opacity: 0.0,
            mist_opacity: 0.34,
            is_dark: false,
        },
        EnvironmentPhase::Midday => PhaseAnchor {
            sky_top: Rgb(116, 184, 236),
            sky_bottom: Rgb(206, 232, 250),
            horizon_glow: Rgb(236, 244, 248),
            bg: Rgb(236, 245, 250),
            rail: Rgb(226, 238, 246),
            surface: Rgb(255, 255, 255),
            surface_subtle: Rgb(232, 242, 248),
            border: Rgb(202, 220, 234),
            ink: Rgb(24, 30, 36),
            ink_secondary: Rgb(76, 90, 102),
            mountain_far: Rgb(164, 194, 210),
            mountain_mid: Rgb(102, 144, 142),
            mountain_near: Rgb(44, 96, 76),
            mountain_shade: Rgb(26, 58, 46),
            sun_color: Rgb(248, 214, 130),
            star_opacity: 0.0,
            mist_opacity: 0.12,
            is_dark: false,
        },
        EnvironmentPhase::Afternoon => PhaseAnchor {
            sky_top: Rgb(168, 194, 212),
            sky_bottom: Rgb(248, 222, 178),
            horizon_glow: Rgb(246, 198, 134),
            bg: Rgb(248, 240, 224),
            rail: Rgb(242, 232, 212),
            surface: Rgb(255, 252, 245),
            surface_subtle: Rgb(244, 233, 212),
            border: Rgb(226, 212, 188),
            ink: Rgb(36, 30, 24),
            ink_secondary: Rgb(98, 86, 70),
            mountain_far: Rgb(192, 182, 160),
            mountain_mid: Rgb(128, 132, 104),
            mountain_near: Rgb(58, 88, 62),
            mountain_shade: Rgb(34, 54, 38),
            sun_color: Rgb(238, 172, 92),
            star_opacity: 0.0,
            mist_opacity: 0.22,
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

/// Weather condition bucket mapped from Open-Meteo WMO weather interpretation codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherCondition {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Haze,
    Windy,
    Drizzle,
    Rain,
    HeavyRain,
    Sleet,
    Hail,
    Snow,
    Blizzard,
    Thunderstorm,
    SevereStorm,
}

impl WeatherCondition {
    /// Map WMO weather codes (`0..=99`) used by Open-Meteo.
    pub fn from_wmo_code(code: u16) -> Self {
        match code {
            0 => Self::Clear,
            1 | 2 => Self::PartlyCloudy,
            3 => Self::Cloudy,
            45 | 48 => Self::Fog,
            51..=55 => Self::Drizzle,
            56 | 57 | 66 | 67 => Self::Sleet,
            61 | 63 | 80 | 81 => Self::Rain,
            65 | 82 => Self::HeavyRain,
            71 | 73 | 77 | 85 => Self::Snow,
            75 | 86 => Self::Blizzard,
            95 => Self::Thunderstorm,
            96 | 99 => Self::Hail,
            _ => Self::Cloudy,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::PartlyCloudy => "partly_cloudy",
            Self::Cloudy => "cloudy",
            Self::Fog => "fog",
            Self::Haze => "haze",
            Self::Windy => "windy",
            Self::Drizzle => "drizzle",
            Self::Rain => "rain",
            Self::HeavyRain => "heavy_rain",
            Self::Sleet => "sleet",
            Self::Hail => "hail",
            Self::Snow => "snow",
            Self::Blizzard => "blizzard",
            Self::Thunderstorm => "thunderstorm",
            Self::SevereStorm => "severe_storm",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::PartlyCloudy => "Partly cloudy",
            Self::Cloudy => "Cloudy",
            Self::Fog => "Misty fog",
            Self::Haze => "Haze & dust",
            Self::Windy => "Windy & breezy",
            Self::Drizzle => "Light drizzle",
            Self::Rain => "Rain",
            Self::HeavyRain => "Heavy downpour",
            Self::Sleet => "Sleet & wintry mix",
            Self::Hail => "Hail & ice pellets",
            Self::Snow => "Snow",
            Self::Blizzard => "Blizzard / heavy snow",
            Self::Thunderstorm => "Thunderstorm",
            Self::SevereStorm => "Severe storm",
        }
    }

    pub fn is_precipitating(&self) -> bool {
        matches!(
            self,
            Self::Drizzle
                | Self::Rain
                | Self::HeavyRain
                | Self::Sleet
                | Self::Hail
                | Self::Snow
                | Self::Blizzard
                | Self::Thunderstorm
                | Self::SevereStorm
        )
    }
}

/// Cached, privacy-safe weather snapshot returned by `/api/environment/weather`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub temperature_c: f32,
    pub weather_code: u16,
    pub condition: WeatherCondition,
    pub cloud_cover_pct: u8,
    pub precipitation_mm: f32,
    pub sunrise_iso: Option<String>,
    pub sunset_iso: Option<String>,
    pub is_day: bool,
    pub fetched_at_unix: i64,
    pub is_stale: bool,
    pub location_label: String,
}

impl WeatherSnapshot {
    /// Extract local minute-of-day (`0..1440`) from an ISO local timestamp like `2027-06-21T05:42`.
    pub fn parse_local_minute(iso: &str) -> Option<f64> {
        let time_part = iso.split('T').nth(1)?;
        let mut parts = time_part.split(':');
        let h: f64 = parts.next()?.parse().ok()?;
        let m: f64 = parts.next()?.parse().ok()?;
        if (0.0..=23.0).contains(&h) && (0.0..=59.0).contains(&m) {
            Some(h * 60.0 + m)
        } else {
            None
        }
    }

    /// Derive `SolarTimes` from provider sunrise/sunset timestamps when both are available.
    pub fn solar_times(&self) -> Option<SolarTimes> {
        let sr = self
            .sunrise_iso
            .as_deref()
            .and_then(Self::parse_local_minute)?;
        let ss = self
            .sunset_iso
            .as_deref()
            .and_then(Self::parse_local_minute)?;
        if ss > sr {
            Some(SolarTimes {
                sunrise_min: sr,
                solar_noon_min: (sr + ss) * 0.5,
                sunset_min: ss,
            })
        } else {
            None
        }
    }
}

/// Global appearance mode persisted per user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentMode {
    AutoTimeWeather,
    AutoTime,
    Light,
    Dark,
    Fixed,
}

impl EnvironmentMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AutoTimeWeather => "auto_time_weather",
            Self::AutoTime => "auto_time",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Fixed => "fixed",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto_time" => Self::AutoTime,
            "light" => Self::Light,
            "dark" => Self::Dark,
            "fixed" => Self::Fixed,
            _ => Self::AutoTimeWeather,
        }
    }
}

/// How the user chooses to share approximate location for sunrise/sunset & weather.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationMode {
    Disabled,
    Auto,
    Manual,
}

impl LocationMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Auto => "auto",
            Self::Manual => "manual",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "manual" => Self::Manual,
            _ => Self::Disabled,
        }
    }
}

/// Coarsen coordinates to 0.1° (~11 km) so precise location is never stored or logged.
pub fn round_approx_coord(deg: f64) -> f64 {
    (deg * 10.0).round() / 10.0
}

/// User-level adaptive environment preferences persisted in PostgreSQL & localStorage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentPreferences {
    #[serde(default = "natural_palette")]
    pub palette: String,
    pub mode: String,
    pub fixed_scene: String,
    pub location_mode: String,
    pub city_label: String,
    pub approx_lat: Option<f64>,
    pub approx_lon: Option<f64>,
    pub timezone: String,
    pub backdrop_opacity_pct: f32,
    pub weather_effects: bool,
    pub reduced_motion: bool,
}

fn natural_palette() -> String {
    "natural".into()
}
impl Default for EnvironmentPreferences {
    fn default() -> Self {
        Self {
            mode: EnvironmentMode::AutoTimeWeather.as_str().to_string(),
            fixed_scene: EnvironmentPhase::Morning.as_str().to_string(),
            location_mode: LocationMode::Disabled.as_str().to_string(),
            city_label: String::new(),
            approx_lat: None,
            approx_lon: None,
            timezone: "UTC".to_string(),
            palette: natural_palette(),
            backdrop_opacity_pct: 8.5,
            weather_effects: true,
            reduced_motion: false,
        }
    }
}

/// Privacy-safe geocoded city result returned by `/api/environment/geocode`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeocodedCity {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    pub timezone: String,
    pub country: Option<String>,
}

/// Privacy-safe manual city preset with approximate coordinates (`0.1°`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CityPreset {
    pub label: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub timezone: &'static str,
}

pub const CURATED_CITIES: &[CityPreset] = &[
    CityPreset {
        label: "Hyderabad, India",
        lat: 17.4,
        lon: 78.5,
        timezone: "Asia/Kolkata",
    },
    CityPreset {
        label: "Bengaluru, India",
        lat: 13.0,
        lon: 77.6,
        timezone: "Asia/Kolkata",
    },
    CityPreset {
        label: "Mumbai, India",
        lat: 19.1,
        lon: 72.9,
        timezone: "Asia/Kolkata",
    },
    CityPreset {
        label: "New Delhi, India",
        lat: 28.6,
        lon: 77.2,
        timezone: "Asia/Kolkata",
    },
    CityPreset {
        label: "London, UK",
        lat: 51.5,
        lon: -0.1,
        timezone: "Europe/London",
    },
    CityPreset {
        label: "New York, USA",
        lat: 40.7,
        lon: -74.0,
        timezone: "America/New_York",
    },
    CityPreset {
        label: "San Francisco, USA",
        lat: 37.8,
        lon: -122.4,
        timezone: "America/Los_Angeles",
    },
    CityPreset {
        label: "Tokyo, Japan",
        lat: 35.7,
        lon: 139.7,
        timezone: "Asia/Tokyo",
    },
    CityPreset {
        label: "Singapore",
        lat: 1.3,
        lon: 103.8,
        timezone: "Asia/Singapore",
    },
    CityPreset {
        label: "Sydney, Australia",
        lat: -33.9,
        lon: 151.2,
        timezone: "Australia/Sydney",
    },
    CityPreset {
        label: "Paris, France",
        lat: 48.9,
        lon: 2.3,
        timezone: "Europe/Paris",
    },
    CityPreset {
        label: "Toronto, Canada",
        lat: 43.7,
        lon: -79.4,
        timezone: "America/Toronto",
    },
];

/// Complete resolved circadian environment snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentState {
    pub phase: EnvironmentPhase,
    pub palette: EnvironmentPalette,
    pub weather_condition: Option<WeatherCondition>,
}

fn shift_hex(hex: &str, target: Rgb, amount: f32) -> String {
    if let Some(rgb) = parse_hex_rgb(hex) {
        rgb.lerp(target, amount).to_hex()
    } else {
        hex.to_string()
    }
}

fn parse_hex_rgb(hex: &str) -> Option<Rgb> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Rgb(r, g, b))
}

/// Subtly modulate a time-resolved palette using live weather conditions.
/// Time remains the primary lighting environment; weather shapes atmosphere without hurting contrast.
pub fn apply_weather_atmosphere(palette: &mut EnvironmentPalette, weather: &WeatherSnapshot) {
    let cloud_factor = (weather.cloud_cover_pct as f32 / 100.0).clamp(0.0, 1.0);
    if palette.is_dark {
        match weather.condition {
            WeatherCondition::Clear => {
                palette.star_opacity = (palette.star_opacity + 0.08).clamp(0.0, 1.0);
            }
            WeatherCondition::PartlyCloudy | WeatherCondition::Cloudy => {
                palette.star_opacity *= 1.0 - cloud_factor * 0.65;
                palette.mist_opacity = (palette.mist_opacity + 0.14).clamp(0.0, 0.85);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(30, 36, 44), 0.25);
            }
            WeatherCondition::Fog => {
                palette.star_opacity *= 0.2;
                palette.mist_opacity = 0.72;
                palette.bg = shift_hex(&palette.bg, Rgb(24, 27, 30), 0.35);
            }
            WeatherCondition::Drizzle | WeatherCondition::Rain | WeatherCondition::Thunderstorm => {
                palette.star_opacity *= 0.12;
                palette.mist_opacity = 0.52;
                palette.bg = shift_hex(&palette.bg, Rgb(14, 18, 26), 0.45);
                palette.rail = shift_hex(&palette.rail, Rgb(19, 24, 32), 0.45);
                palette.surface = shift_hex(&palette.surface, Rgb(24, 28, 36), 0.32);
                palette.border = shift_hex(&palette.border, Rgb(42, 48, 60), 0.38);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(12, 16, 26), 0.5);
                palette.mountain_near = shift_hex(&palette.mountain_near, Rgb(22, 34, 42), 0.45);
            }
            WeatherCondition::HeavyRain | WeatherCondition::SevereStorm => {
                palette.star_opacity = 0.0;
                palette.mist_opacity = 0.64;
                palette.bg = shift_hex(&palette.bg, Rgb(12, 18, 24), 0.62);
                palette.rail = shift_hex(&palette.rail, Rgb(16, 24, 30), 0.6);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(10, 18, 24), 0.72);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(24, 38, 46), 0.6);
            }
            WeatherCondition::Sleet | WeatherCondition::Hail => {
                palette.star_opacity *= 0.15;
                palette.mist_opacity = 0.58;
                palette.bg = shift_hex(&palette.bg, Rgb(20, 28, 36), 0.5);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(30, 44, 58), 0.55);
            }
            WeatherCondition::Windy => {
                palette.star_opacity *= 0.75;
                palette.mist_opacity = 0.24;
            }
            WeatherCondition::Haze => {
                palette.star_opacity *= 0.22;
                palette.mist_opacity = 0.68;
                palette.bg = shift_hex(&palette.bg, Rgb(42, 34, 24), 0.42);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(84, 66, 44), 0.46);
            }
            WeatherCondition::Snow | WeatherCondition::Blizzard => {
                palette.star_opacity *= 0.2;
                palette.mist_opacity = 0.62;
                palette.bg = shift_hex(&palette.bg, Rgb(24, 30, 38), 0.35);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(76, 86, 98), 0.45);
            }
        }
    } else {
        match weather.condition {
            WeatherCondition::Clear => {
                palette.mist_opacity = (palette.mist_opacity * 0.75).clamp(0.06, 0.8);
            }
            WeatherCondition::PartlyCloudy | WeatherCondition::Cloudy => {
                let k = 0.14 + cloud_factor * 0.22;
                palette.bg = shift_hex(&palette.bg, Rgb(232, 234, 236), k);
                palette.rail = shift_hex(&palette.rail, Rgb(224, 227, 230), k);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(182, 190, 198), k + 0.1);
                palette.horizon_glow = shift_hex(&palette.horizon_glow, Rgb(212, 214, 216), k);
                palette.mist_opacity = (palette.mist_opacity + 0.18).clamp(0.0, 0.85);
            }
            WeatherCondition::Fog => {
                palette.bg = shift_hex(&palette.bg, Rgb(234, 236, 235), 0.36);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(214, 218, 218), 0.42);
                palette.mist_opacity = 0.78;
            }
            WeatherCondition::Drizzle | WeatherCondition::Rain | WeatherCondition::Thunderstorm => {
                palette.bg = shift_hex(&palette.bg, Rgb(222, 228, 232), 0.42);
                palette.rail = shift_hex(&palette.rail, Rgb(214, 221, 226), 0.44);
                palette.surface = shift_hex(&palette.surface, Rgb(245, 247, 249), 0.38);
                palette.surface_subtle =
                    shift_hex(&palette.surface_subtle, Rgb(225, 231, 236), 0.4);
                palette.border = shift_hex(&palette.border, Rgb(196, 205, 212), 0.45);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(146, 160, 174), 0.48);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(206, 214, 220), 0.42);
                palette.mountain_far = shift_hex(&palette.mountain_far, Rgb(154, 166, 176), 0.4);
                palette.mountain_mid = shift_hex(&palette.mountain_mid, Rgb(96, 114, 124), 0.36);
                palette.mist_opacity = 0.56;
            }
            WeatherCondition::HeavyRain | WeatherCondition::SevereStorm => {
                palette.bg = shift_hex(&palette.bg, Rgb(198, 208, 214), 0.56);
                palette.rail = shift_hex(&palette.rail, Rgb(186, 198, 206), 0.56);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(86, 108, 122), 0.66);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(148, 166, 176), 0.56);
                palette.mist_opacity = 0.68;
            }
            WeatherCondition::Sleet | WeatherCondition::Hail => {
                palette.bg = shift_hex(&palette.bg, Rgb(216, 228, 236), 0.52);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(152, 176, 196), 0.56);
                palette.mist_opacity = 0.6;
            }
            WeatherCondition::Windy => {
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(176, 212, 234), 0.34);
                palette.mist_opacity = 0.22;
            }
            WeatherCondition::Haze => {
                palette.bg = shift_hex(&palette.bg, Rgb(232, 218, 196), 0.46);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(206, 186, 152), 0.54);
                palette.sky_bottom = shift_hex(&palette.sky_bottom, Rgb(228, 212, 182), 0.48);
                palette.mist_opacity = 0.72;
            }
            WeatherCondition::Snow | WeatherCondition::Blizzard => {
                palette.bg = shift_hex(&palette.bg, Rgb(238, 242, 246), 0.58);
                palette.rail = shift_hex(&palette.rail, Rgb(232, 236, 242), 0.54);
                palette.sky_top = shift_hex(&palette.sky_top, Rgb(216, 224, 232), 0.64);
                palette.mountain_far = shift_hex(&palette.mountain_far, Rgb(216, 222, 228), 0.58);
                palette.mist_opacity = 0.7;
            }
        }
    }
}

/// Resolve both circadian phase and weather-modulated atmospheric palette.
pub fn resolve_environment_with_weather(
    minute_of_day: f32,
    solar: Option<SolarTimes>,
    fixed_phase: Option<EnvironmentPhase>,
    weather: Option<&WeatherSnapshot>,
) -> EnvironmentState {
    let effective_solar = solar.or_else(|| weather.and_then(|w| w.solar_times()));
    let mut state = resolve_environment(minute_of_day, effective_solar, fixed_phase);
    if let Some(w) = weather {
        apply_weather_atmosphere(&mut state.palette, w);
        state.weather_condition = Some(w.condition);
    }
    state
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
            weather_condition: None,
        };
    }

    let s = solar.unwrap_or_default();
    let sr = s.sunrise_min as f32;
    let ss = s.sunset_min as f32;
    let m = minute_of_day.rem_euclid(1440.0);

    // Exact local-time phase windows (device local clock):
    // Morning:   4:00 AM – 12:00 PM (240..720) — Dawn lighting 4:00–6:00 AM, Morning 6:00–12:00 PM
    // Afternoon: 12:00 PM – 5:00 PM (720..1020) — Midday lighting 12:00–2:30 PM, Afternoon 2:30–5:00 PM
    // Evening:   5:00 PM – 9:00 PM (1020..1260) — Sunset/Evening atmosphere
    // Night:     9:00 PM – 4:00 AM (1260..1440, 0..240) — Dark moonlit atmosphere
    let dawn_start = 240.0_f32; // 4:00 AM
    let morning_start = 360.0_f32; // 6:00 AM
    let midday_start = 720.0_f32; // 12:00 PM
    let afternoon_start = 870.0_f32; // 2:30 PM
    let sunset_start = 1020.0_f32; // 5:00 PM
    let night_start = 1260.0_f32; // 9:00 PM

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

    EnvironmentState {
        phase,
        palette,
        weather_condition: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_phases_resolve_correctly_with_synchronized_greetings() {
        let cases = [
            (60.0, EnvironmentPhase::Night, "Quiet Night"), // 1:00 AM
            (239.0, EnvironmentPhase::Night, "Quiet Night"), // 3:59 AM
            (240.0, EnvironmentPhase::Dawn, "Good Morning"), // 4:00 AM
            (360.0, EnvironmentPhase::Morning, "Good Morning"), // 6:00 AM
            (510.0, EnvironmentPhase::Morning, "Good Morning"), // 8:30 AM
            (630.0, EnvironmentPhase::Morning, "Good Morning"), // 10:30 AM
            (719.0, EnvironmentPhase::Morning, "Good Morning"), // 11:59 AM
            (720.0, EnvironmentPhase::Midday, "Good Afternoon"), // 12:00 PM
            (900.0, EnvironmentPhase::Afternoon, "Good Afternoon"), // 3:00 PM
            (1019.0, EnvironmentPhase::Afternoon, "Good Afternoon"), // 4:59 PM
            (1020.0, EnvironmentPhase::Sunset, "Good Evening"), // 5:00 PM
            (1259.0, EnvironmentPhase::Sunset, "Good Evening"), // 8:59 PM
            (1260.0, EnvironmentPhase::Night, "Quiet Night"), // 9:00 PM
            (1380.0, EnvironmentPhase::Night, "Quiet Night"), // 11:00 PM
        ];
        for (min, expected_phase, expected_greeting) in cases {
            let state = resolve_environment(min, None, None);
            assert_eq!(state.phase, expected_phase, "minute {min}");
            assert_eq!(state.phase.greeting(), expected_greeting, "minute {min}");
        }
    }

    #[test]
    fn midnight_is_always_night_never_evening_or_morning() {
        for min in [0.0, 1.0, 15.0, 1439.0] {
            let state = resolve_environment(min, None, None);
            assert_eq!(state.phase, EnvironmentPhase::Night);
            assert!(state.palette.is_dark);
            assert_ne!(state.phase.greeting(), "Good Evening");
            assert_ne!(state.phase.greeting(), "Good Morning");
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

    #[test]
    fn wmo_weather_codes_and_approx_coord_rounding() {
        assert_eq!(WeatherCondition::from_wmo_code(0), WeatherCondition::Clear);
        assert_eq!(
            WeatherCondition::from_wmo_code(2),
            WeatherCondition::PartlyCloudy
        );
        assert_eq!(WeatherCondition::from_wmo_code(3), WeatherCondition::Cloudy);
        assert_eq!(WeatherCondition::from_wmo_code(45), WeatherCondition::Fog);
        assert_eq!(
            WeatherCondition::from_wmo_code(53),
            WeatherCondition::Drizzle
        );
        assert_eq!(WeatherCondition::from_wmo_code(61), WeatherCondition::Rain);
        assert_eq!(WeatherCondition::from_wmo_code(73), WeatherCondition::Snow);
        assert_eq!(
            WeatherCondition::from_wmo_code(95),
            WeatherCondition::Thunderstorm
        );
        assert_eq!(round_approx_coord(17.385049), 17.4);
        assert_eq!(round_approx_coord(78.486671), 78.5);
    }

    #[test]
    fn weather_modifies_atmosphere_while_preserving_time_phase() {
        let rainy = WeatherSnapshot {
            temperature_c: 18.5,
            weather_code: 63,
            condition: WeatherCondition::Rain,
            cloud_cover_pct: 92,
            precipitation_mm: 2.4,
            sunrise_iso: Some("2027-06-21T05:45".to_string()),
            sunset_iso: Some("2027-06-21T18:55".to_string()),
            is_day: true,
            fetched_at_unix: 1_700_000_000,
            is_stale: false,
            location_label: "Hyderabad, India".to_string(),
        };
        let dry_morning = resolve_environment(510.0, None, Some(EnvironmentPhase::Morning));
        let rainy_morning = resolve_environment_with_weather(
            510.0,
            None,
            Some(EnvironmentPhase::Morning),
            Some(&rainy),
        );
        assert_eq!(rainy_morning.phase, EnvironmentPhase::Morning);
        assert_eq!(
            rainy_morning.weather_condition,
            Some(WeatherCondition::Rain)
        );
        assert_ne!(rainy_morning.palette.bg, dry_morning.palette.bg);
        assert!(rainy_morning.palette.mist_opacity > dry_morning.palette.mist_opacity);
        assert_eq!(
            WeatherSnapshot::parse_local_minute("2027-06-21T05:45"),
            Some(345.0)
        );
    }
}
