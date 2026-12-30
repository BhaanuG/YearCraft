-- Non-destructive table for per-user customizable daily targets & day-phase schedule hours.
CREATE TABLE IF NOT EXISTS user_personal_targets (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    water_target_glasses SMALLINT NOT NULL DEFAULT 8 CHECK (water_target_glasses BETWEEN 1 AND 30),
    steps_target INT NOT NULL DEFAULT 8000 CHECK (steps_target BETWEEN 500 AND 100000),
    sleep_target_hours REAL NOT NULL DEFAULT 8.0 CHECK (sleep_target_hours BETWEEN 3.0 AND 16.0),
    focus_target_minutes INT NOT NULL DEFAULT 90 CHECK (focus_target_minutes BETWEEN 10 AND 720),
    morning_start_hour SMALLINT NOT NULL DEFAULT 4 CHECK (morning_start_hour BETWEEN 0 AND 23),
    afternoon_start_hour SMALLINT NOT NULL DEFAULT 12 CHECK (afternoon_start_hour BETWEEN 0 AND 23),
    evening_start_hour SMALLINT NOT NULL DEFAULT 17 CHECK (evening_start_hour BETWEEN 0 AND 23),
    night_start_hour SMALLINT NOT NULL DEFAULT 21 CHECK (night_start_hour BETWEEN 0 AND 23),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
