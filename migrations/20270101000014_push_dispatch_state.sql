-- Non-destructive persistent scheduling state for duplicate-free Web Push delivery.
ALTER TABLE wellness_prefs
    ADD COLUMN IF NOT EXISTS next_due_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

ALTER TABLE wellness_prefs
    ADD COLUMN IF NOT EXISTS last_dispatched_at TIMESTAMPTZ;

ALTER TABLE wellness_prefs
    ADD COLUMN IF NOT EXISTS rotation_index INT NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_wellness_prefs_due
    ON wellness_prefs (next_due_at)
    WHERE enabled = TRUE;
