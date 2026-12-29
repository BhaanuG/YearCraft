//! Privacy-safe, cached Open-Meteo weather & geocoding client (free, non-commercial use).
//! - Weather: https://api.open-meteo.com/v1/forecast (20-minute TTL cache)
//! - Geocoding: https://geocoding-api.open-meteo.com/v1/search (24-hour TTL cache)
//! - Coarsens coordinates to 0.1° (~11 km) before caching or querying upstream.
//! - Deduplicates concurrent upstream weather requests per rounded coordinate bucket.
//! - Respects HTTP 429 rate limits with cooldown backoff and stale-cache fallback.
//! - Never logs exact coordinates or user identifiers.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Mutex as AsyncMutex;
use yearcraft_shared::environment::{
    round_approx_coord, GeocodedCity, WeatherCondition, WeatherSnapshot,
};

const WEATHER_CACHE_TTL: Duration = Duration::from_secs(20 * 60);
const GEOCODE_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_RATE_LIMIT_BACKOFF: Duration = Duration::from_secs(10 * 60);
const DEFAULT_RATE_LIMIT_BACKOFF: Duration = Duration::from_secs(60);

#[derive(Clone)]
struct WeatherCacheEntry {
    snapshot: WeatherSnapshot,
    cached_at: Instant,
}

#[derive(Clone)]
struct GeocodeCacheEntry {
    results: Vec<GeocodedCity>,
    cached_at: Instant,
}

#[derive(Clone)]
pub struct WeatherCache {
    weather_entries: Arc<Mutex<HashMap<(i32, i32), WeatherCacheEntry>>>,
    geocode_entries: Arc<Mutex<HashMap<String, GeocodeCacheEntry>>>,
    in_flight_lock: Arc<AsyncMutex<()>>,
    backoff_until: Arc<Mutex<Option<Instant>>>,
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
            .timeout(Duration::from_secs(7))
            .user_agent("YearCraft/0.1 (free non-commercial personal planner)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            weather_entries: Arc::new(Mutex::new(HashMap::new())),
            geocode_entries: Arc::new(Mutex::new(HashMap::new())),
            in_flight_lock: Arc::new(AsyncMutex::new(())),
            backoff_until: Arc::new(Mutex::new(None)),
            client,
        }
    }

    fn is_backed_off(&self) -> bool {
        self.backoff_until
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    fn set_backoff_from_response(&self, resp: &reqwest::Response) {
        let secs = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .map(Duration::from_secs)
            .unwrap_or(DEFAULT_RATE_LIMIT_BACKOFF)
            .min(MAX_RATE_LIMIT_BACKOFF);
        if let Ok(mut g) = self.backoff_until.lock() {
            *g = Some(Instant::now() + secs);
        }
        tracing::warn!(
            "Open-Meteo rate limit (429) hit; pausing upstream requests for {}s",
            secs.as_secs()
        );
    }

    fn get_cached_weather(&self, key: (i32, i32)) -> Option<WeatherCacheEntry> {
        self.weather_entries.lock().ok()?.get(&key).cloned()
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

        // Fast-path fresh cache hit (zero lock contention with upstream).
        if let Some(entry) = self.get_cached_weather(key) {
            if entry.cached_at.elapsed() < WEATHER_CACHE_TTL {
                return Some(apply_label(entry.snapshot, location_label, false));
            }
        }

        // Respect rate-limit backoff immediately by returning stale cache if present.
        if self.is_backed_off() {
            return self
                .get_cached_weather(key)
                .map(|e| apply_label(e.snapshot, location_label, true));
        }

        // Deduplicate concurrent upstream fetches for the same coordinate bucket.
        let _guard = self.in_flight_lock.lock().await;
        if let Some(entry) = self.get_cached_weather(key) {
            if entry.cached_at.elapsed() < WEATHER_CACHE_TTL {
                return Some(apply_label(entry.snapshot, location_label, false));
            }
        }
        if self.is_backed_off() {
            return self
                .get_cached_weather(key)
                .map(|e| apply_label(e.snapshot, location_label, true));
        }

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
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                self.set_backoff_from_response(&resp);
            }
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
                    if let Ok(mut guard) = self.weather_entries.lock() {
                        guard.insert(
                            key,
                            WeatherCacheEntry {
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
        self.get_cached_weather(key)
            .map(|e| apply_label(e.snapshot, location_label, true))
    }

    /// Search cities via Open-Meteo Geocoding API (no API key required).
    /// Cached for 24 hours per normalized query; coordinates coarsened to 0.1°.
    pub async fn search_cities(&self, raw_query: &str) -> Result<Vec<GeocodedCity>, &'static str> {
        let query = raw_query.trim();
        if query.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let cache_key = query.to_ascii_lowercase();
        if let Some(entry) = self
            .geocode_entries
            .lock()
            .ok()
            .and_then(|g| g.get(&cache_key).cloned())
        {
            if entry.cached_at.elapsed() < GEOCODE_CACHE_TTL {
                return Ok(entry.results);
            }
        }
        if self.is_backed_off() {
            return Err("Location search is temporarily rate-limited. Please try again shortly.");
        }

        let resp = self
            .client
            .get("https://geocoding-api.open-meteo.com/v1/search")
            .query(&[
                ("name", query),
                ("count", "6"),
                ("language", "en"),
                ("format", "json"),
            ])
            .send()
            .await
            .map_err(|_| "Location search is currently unavailable.")?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            self.set_backoff_from_response(&resp);
            return Err("Location search is temporarily rate-limited. Please try again shortly.");
        }
        if !resp.status().is_success() {
            return Err("Location search is currently unavailable.");
        }

        let parsed = resp
            .json::<OpenMeteoGeocodeResponse>()
            .await
            .map_err(|_| "Could not read location search results.")?;

        let results: Vec<GeocodedCity> = parsed
            .results
            .into_iter()
            .map(|item| {
                let mut parts = vec![item.name.clone()];
                if let Some(admin) = item.admin1.as_deref().filter(|s| !s.is_empty()) {
                    if !admin.eq_ignore_ascii_case(&item.name) {
                        parts.push(admin.to_string());
                    }
                }
                if let Some(country) = item.country.as_deref().filter(|s| !s.is_empty()) {
                    parts.push(country.to_string());
                }
                GeocodedCity {
                    label: parts.join(", "),
                    lat: round_approx_coord(item.latitude),
                    lon: round_approx_coord(item.longitude),
                    timezone: item.timezone.unwrap_or_else(|| "UTC".to_string()),
                    country: item.country,
                }
            })
            .collect();

        if let Ok(mut guard) = self.geocode_entries.lock() {
            guard.insert(
                cache_key,
                GeocodeCacheEntry {
                    results: results.clone(),
                    cached_at: Instant::now(),
                },
            );
        }
        Ok(results)
    }
}

fn apply_label(mut snap: WeatherSnapshot, label: &str, stale: bool) -> WeatherSnapshot {
    if !label.trim().is_empty() {
        snap.location_label = label.trim().to_string();
    }
    if stale {
        snap.is_stale = true;
    }
    snap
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

#[derive(Deserialize)]
struct OpenMeteoGeocodeResponse {
    #[serde(default)]
    results: Vec<OpenMeteoGeocodeResult>,
}

#[derive(Deserialize)]
struct OpenMeteoGeocodeResult {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    admin1: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
}
