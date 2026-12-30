-- Non-destructive tables for persistent wellness schedule, cross-device reminder history & Web Push subscriptions.
CREATE TABLE IF NOT EXISTS wellness_prefs (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    interval_minutes INT NOT NULL DEFAULT 30 CHECK (interval_minutes BETWEEN 5 AND 240),
    quiet_start_hour SMALLINT NOT NULL DEFAULT 22 CHECK (quiet_start_hour BETWEEN 0 AND 23),
    quiet_end_hour SMALLINT NOT NULL DEFAULT 7 CHECK (quiet_end_hour BETWEEN 0 AND 23),
    hydration_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    stretch_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    eye_rest_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    mood_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    breathing_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    muted_until_unix BIGINT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS wellness_reminder_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('completed', 'snoozed', 'dismissed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_wellness_events_user_created
    ON wellness_reminder_events (user_id, created_at DESC);

CREATE TABLE IF NOT EXISTS push_subscriptions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    endpoint TEXT NOT NULL,
    p256dh TEXT NOT NULL,
    auth_secret TEXT NOT NULL,
    user_agent TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, endpoint)
);
