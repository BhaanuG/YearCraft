-- Non-destructive extension: persist user currency and planning year preferences.
ALTER TABLE user_preferences
    ADD COLUMN IF NOT EXISTS currency TEXT NOT NULL DEFAULT 'INR';

ALTER TABLE user_preferences
    ADD COLUMN IF NOT EXISTS planning_year SMALLINT NOT NULL DEFAULT 2027;
