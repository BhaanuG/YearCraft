-- Non-destructive tables for YearCraft Personal Intelligence Engine feedback & consent.
CREATE TABLE IF NOT EXISTS intelligence_prefs (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    finance_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    goals_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    scheduling_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    habits_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    wellness_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS recommendation_feedback (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rec_key TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('accepted', 'dismissed', 'snoozed')),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, rec_key)
);
