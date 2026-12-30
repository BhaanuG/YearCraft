ALTER TABLE tasks ADD COLUMN estimate_minutes int CHECK(estimate_minutes BETWEEN 1 AND 43200),
    ADD COLUMN prerequisite uuid REFERENCES tasks ON DELETE SET NULL,
    ADD CONSTRAINT no_self_dependency CHECK(prerequisite<>id);
ALTER TABLE calendar_events ADD COLUMN task_id uuid REFERENCES tasks ON DELETE SET NULL;
CREATE INDEX task_focus_history ON focus_sessions(user_id,task_id) WHERE mode<>'break';
CREATE INDEX task_schedule ON calendar_events(user_id,event_date,task_id);
CREATE TABLE work_hours(
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    starts time NOT NULL, ends time NOT NULL CHECK(ends<>starts),
    weekdays text NOT NULL CHECK(weekdays ~ '^[1-7]{1,7}$'),
    pause int NOT NULL CHECK(pause BETWEEN 1 AND 60)
);
CREATE TRIGGER hours_changed AFTER INSERT OR UPDATE OR DELETE ON work_hours
    FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence();

-- Keep suggested times fresh without revisiting unrelated categories.
CREATE FUNCTION schedule_tick() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT FROM work_hours WHERE user_id=NEW.user_id)
        AND coalesce((SELECT enabled AND scheduling_enabled FROM intelligence_prefs WHERE user_id=NEW.user_id),true) THEN
        NEW.due_at:=least(NEW.daily_at,now()+interval '15 minutes');
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER schedule_refresh BEFORE UPDATE OF daily_at ON intelligence_jobs
    FOR EACH ROW EXECUTE FUNCTION schedule_tick();
