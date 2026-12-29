-- Non-destructive table for per-user adaptive environment & approximate location preferences.
-- Precise coordinates and location history are intentionally never stored.
CREATE TABLE IF NOT EXISTS user_environment_prefs (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'auto_time_weather',
    fixed_scene TEXT NOT NULL DEFAULT 'morning',
    location_mode TEXT NOT NULL DEFAULT 'disabled',
    city_label TEXT NOT NULL DEFAULT '',
    approx_lat DOUBLE PRECISION,
    approx_lon DOUBLE PRECISION,
    timezone TEXT NOT NULL DEFAULT 'UTC',
    backdrop_opacity_pct REAL NOT NULL DEFAULT 8.5,
    weather_effects BOOLEAN NOT NULL DEFAULT TRUE,
    reduced_motion BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
