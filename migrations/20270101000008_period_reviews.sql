CREATE TABLE period_reviews (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    period text NOT NULL CHECK(period IN ('week','month','quarter','year')),
    starts_on date NOT NULL,
    ends_before date NOT NULL,
    completed_tasks bigint NOT NULL,
    focus_minutes bigint NOT NULL,
    PRIMARY KEY(user_id,period,starts_on)
);
CREATE INDEX tasks_completed_review ON tasks(user_id,completed_at) WHERE completed;

CREATE FUNCTION summarize_periods() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    zone_name text;
    local_day date;
    unit text;
    first_day date;
    boundary date;
    start_time timestamptz;
    end_time timestamptz;
BEGIN
    IF NOT coalesce((SELECT enabled AND scheduling_enabled FROM intelligence_prefs
        WHERE user_id=NEW.user_id),true) THEN
        DELETE FROM period_reviews WHERE user_id=NEW.user_id;
        RETURN NULL;
    END IF;
    SELECT coalesce(e.timezone,p.timezone) INTO zone_name FROM user_preferences p
        LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=NEW.user_id;
    local_day:=(now() AT TIME ZONE zone_name)::date;
    -- Catch up to the last closed period of each kind without replaying missed ticks.
    FOREACH unit IN ARRAY ARRAY['week','month','quarter','year'] LOOP
        boundary:=date_trunc(unit,local_day::timestamp)::date;
        first_day:=(boundary-CASE unit WHEN 'quarter' THEN interval '3 months'
            ELSE ('1 '||unit)::interval END)::date;
        IF EXISTS(SELECT FROM period_reviews WHERE user_id=NEW.user_id AND period=unit
            AND starts_on=first_day) THEN CONTINUE; END IF;
        start_time:=first_day::timestamp AT TIME ZONE zone_name;
        end_time:=boundary::timestamp AT TIME ZONE zone_name;
        INSERT INTO period_reviews VALUES(NEW.user_id,unit,first_day,boundary,
            (SELECT count(*) FROM tasks WHERE user_id=NEW.user_id AND completed
                AND completed_at>=start_time AND completed_at<end_time),
            (SELECT coalesce(sum(actual_minutes),0) FROM focus_sessions WHERE user_id=NEW.user_id
                AND mode<>'break' AND actual_minutes>0 AND ended_at>=started_at
                AND started_at>=start_time AND started_at<end_time));
    END LOOP;
    RETURN NULL;
END $$;

CREATE TRIGGER period_rollover AFTER UPDATE OF daily_at ON intelligence_jobs
    FOR EACH ROW EXECUTE FUNCTION summarize_periods();

CREATE FUNCTION remove_period_reviews() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='DELETE' OR NOT NEW.enabled OR NOT NEW.scheduling_enabled THEN
        DELETE FROM period_reviews WHERE user_id=coalesce(NEW.user_id,OLD.user_id);
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER withdraw_reviews AFTER INSERT OR UPDATE OR DELETE ON intelligence_prefs
    FOR EACH ROW EXECUTE FUNCTION remove_period_reviews();

UPDATE intelligence_jobs SET due_at=now(),retry_at=now(),daily_at=now(),lease=NULL;
