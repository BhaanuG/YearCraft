-- Existing true values cannot distinguish default consent from explicit opt-in.
ALTER TABLE intelligence_prefs ALTER COLUMN wellness_enabled SET DEFAULT false;
UPDATE intelligence_prefs SET wellness_enabled=false WHERE wellness_enabled;

CREATE TABLE intelligence_jobs (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    due_at timestamptz NOT NULL DEFAULT now(),
    lease uuid,
    retry_at timestamptz NOT NULL DEFAULT now(),
    recommendations jsonb
);
CREATE INDEX intelligence_due ON intelligence_jobs ((greatest(due_at,retry_at)));

CREATE FUNCTION invalidate_intelligence() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner_id uuid := coalesce(NEW.user_id, OLD.user_id);
BEGIN
    IF NOT EXISTS (SELECT FROM users WHERE id=owner_id) THEN RETURN NULL; END IF;
    INSERT INTO intelligence_jobs(user_id) VALUES(owner_id)
    ON CONFLICT(user_id) DO UPDATE SET due_at=now(), retry_at=now(), lease=NULL, recommendations=NULL;
    RETURN NULL;
END $$;

DO $$
DECLARE source text;
BEGIN
    FOREACH source IN ARRAY ARRAY['user_preferences','user_environment_prefs','intelligence_prefs',
        'tasks','goals','goal_milestones','habits','habit_logs','health_logs',
        'transactions','savings_goals','focus_sessions','calendar_events','budgets','daily_moods','workouts']
    LOOP
        EXECUTE format('CREATE TRIGGER refresh_insights AFTER INSERT OR UPDATE OR DELETE ON %I
            FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence()',source);
    END LOOP;
END $$;
INSERT INTO intelligence_jobs(user_id) SELECT id FROM users;
