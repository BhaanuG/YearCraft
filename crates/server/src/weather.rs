//! Privacy-safe, cached Open-Meteo weather client.
//! - Coarsens coordinates to 0.1° (~11 km) before caching or querying upstream.
//! - Never logs exact coordinates or user identifiers.
//! - Caches responses for 20 minutes and returns stale cached data if upstream is unreachable.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use yearcraft_shared::environment::{round_approx_coord, WeatherCondition, WeatherSnapshot};

const CACHE_TTL: Duration = Duration::from_secs(20 * 60);

#[derive(Clone)]
struct CacheEntry {
    snapshot: WeatherSnapshot,
    cached_at: Instant,
}

#[derive(Clone)]
pub struct WeatherCache {
    entries: Arc<Mutex<HashMap<(i32, i32), CacheEntry>>>,
    client: reqwest::Client,
}

impl Default for WeatherCache {
    fn default() -> Self {
        Self::new()
    }
}

impl WeatherCache {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent("YearCraft/0.1 (personal planner)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
            client,
        }
    }

    pub async fn fetch_weather(
        &self,
        raw_lat: f64,
        raw_lon: f64,
        timezone: &str,
        location_label: &str,
    ) -> Option<WeatherSnapshot> {
        let lat = round_approx_coord(raw_lat.clamp(-85.0, 85.0));
        let lon = round_approx_coord(raw_lon.clamp(-180.0, 180.0));
        let key = ((lat * 10.0).round() as i32, (lon * 10.0).round() as i32);

        // Return fresh cached entry if within TTL.
        let cached = {
            let guard = self.entries.lock().ok()?;
            guard.get(&key).cloned()
        };
        if let Some(entry) = &cached {
            if entry.cached_at.elapsed() < CACHE_TTL {
                let mut snap = entry.snapshot.clone();
                if !location_label.trim().is_empty() {
                    snap.location_label = location_label.trim().to_string();
                }
                return Some(snap);
            }
        }

        // Open-Meteo API: no API key required for non-commercial/development use.
        let tz_param = if timezone.trim().is_empty() {
            "auto"
        } else {
            timezone.trim()
        };
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={lat:.1}&longitude={lon:.1}\
             &current=temperature_2m,weather_code,cloud_cover,precipitation,is_day\
             &daily=sunrise,sunset&timezone={tz_param}&forecast_days=1"
        );

        match self.client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(parsed) = resp.json::<OpenMeteoResponse>().await {
                    let condition = WeatherCondition::from_wmo_code(parsed.current.weather_code);
                    let snapshot = WeatherSnapshot {
                        temperature_c: parsed.current.temperature_2m,
                        weather_code: parsed.current.weather_code,
                        condition,
                        cloud_cover_pct: parsed.current.cloud_cover.min(100),
                        precipitation_mm: parsed.current.precipitation.max(0.0),
                        sunrise_iso: parsed.daily.sunrise.into_iter().next(),
                        sunset_iso: parsed.daily.sunset.into_iter().next(),
                        is_day: parsed.current.is_day == 1,
                        fetched_at_unix: chrono::Utc::now().timestamp(),
                        is_stale: false,
                        location_label: location_label.trim().to_string(),
                    };
                    if let Ok(mut guard) = self.entries.lock() {
                        guard.insert(
                            key,
                            CacheEntry {
                                snapshot: snapshot.clone(),
                                cached_at: Instant::now(),
                            },
                        );
                    }
                    return Some(snapshot);
                }
            }
            _ => {
                tracing::warn!("Open-Meteo weather request unavailable; checking stale cache");
            }
        }

        // Graceful fallback: return stale cached snapshot clearly flagged if available.
        cached.map(|mut e| {
            e.snapshot.is_stale = true;
            if !location_label.trim().is_empty() {
                e.snapshot.location_label = location_label.trim().to_string();
            }
            e.snapshot
        })
    }
}

#[derive(Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
    daily: OpenMeteoDaily,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: f32,
    weather_code: u16,
    cloud_cover: u8,
    precipitation: f32,
    is_day: u8,
}

#[derive(Deserialize)]
struct OpenMeteoDaily {
    #[serde(default)]
    sunrise: Vec<String>,
    #[serde(default)]
    sunset: Vec<String>,
}
