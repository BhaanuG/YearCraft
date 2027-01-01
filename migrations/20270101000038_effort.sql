CREATE TABLE effort_forecasts (
 user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 task_id uuid NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
 issued_at timestamptz NOT NULL,
 model text NOT NULL,
 samples bigint NOT NULL CHECK(samples>=3),
 median_minutes bigint NOT NULL,
 last_minutes bigint NOT NULL,
 predicted bigint NOT NULL,
 PRIMARY KEY(user_id,task_id)
);

-- Keep outcomes in the source records so corrections never leave a stale score.
CREATE VIEW effort_results AS
 SELECT e.*, lower(trim(t.title)) AS label, sum(f.actual_minutes) AS observed
 FROM effort_forecasts e JOIN tasks t ON t.user_id=e.user_id AND t.id=e.task_id
 JOIN focus_sessions f ON f.user_id=e.user_id AND f.task_id=t.id
 WHERE t.completed AND t.completed_at>e.issued_at AND t.completed_at<=now()
 AND e.issued_at>=now()-interval '180 days'
 AND f.mode<>'break' AND f.actual_minutes>0
 GROUP BY e.user_id,e.task_id,t.id
 HAVING bool_and(f.started_at>=e.issued_at AND f.ended_at BETWEEN f.started_at AND t.completed_at)
 AND count(f.ended_at)=count(*);

CREATE FUNCTION effort_model(owner_id uuid)
RETURNS TABLE(label text,samples bigint,median_minutes bigint,last_minutes bigint,duration bigint)
LANGUAGE sql STABLE AS $$
 WITH totals AS (
 SELECT t.id,t.completed_at,lower(trim(t.title)) task_name,sum(f.actual_minutes) minutes
 FROM tasks t JOIN focus_sessions f ON f.user_id=owner_id AND f.task_id=t.id
 LEFT JOIN planning_preferences a ON a.user_id=owner_id
 WHERE t.user_id=owner_id AND t.completed AND t.completed_at BETWEEN now()-interval '180 days' AND now()
 AND coalesce(a.adaptive,true) AND f.mode<>'break' AND f.actual_minutes>0 AND trim(t.title)<>''
 AND NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=owner_id AND NOT(enabled AND scheduling_enabled))
 GROUP BY t.id
 HAVING bool_and(f.started_at>greatest(now()-interval '180 days',a.reset_at)
 AND f.ended_at BETWEEN f.started_at AND t.completed_at) AND count(f.ended_at)=count(*)),
 candidates AS (
 SELECT task_name,count(*) n,percentile_disc(0.5) WITHIN GROUP(ORDER BY minutes) med,
 (array_agg(minutes ORDER BY completed_at DESC,id))[1] recent
 FROM totals GROUP BY task_name HAVING count(*)>=3),
 baseline_wins AS (
 SELECT r.label FROM effort_results r WHERE r.user_id=owner_id
 GROUP BY r.label HAVING count(*)>=3 AND
 (sum(abs(r.last_minutes-r.observed))<=sum(abs(r.median_minutes-r.observed))
 OR sum(power((r.last_minutes-r.observed)::numeric,2))<sum(power((r.median_minutes-r.observed)::numeric,2))))
 SELECT task_name,n,med,recent,CASE WHEN b.label IS NULL THEN med ELSE recent END
 FROM candidates LEFT JOIN baseline_wins b ON b.label=task_name
$$;

CREATE OR REPLACE FUNCTION comparable_minutes(owner_id uuid)
RETURNS TABLE(label text,duration bigint) LANGUAGE sql STABLE AS $$
 SELECT m.label,m.duration FROM effort_model(owner_id) m
$$;

CREATE FUNCTION record_effort() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 DELETE FROM effort_forecasts WHERE user_id=NEW.user_id AND issued_at<now()-interval '180 days';
 INSERT INTO effort_forecasts
 SELECT NEW.user_id,t.id,NEW.last_success_at,'same-title-focus-v1',m.samples,m.median_minutes,m.last_minutes,m.duration
 FROM tasks t JOIN effort_model(NEW.user_id) m ON m.label=lower(trim(t.title))
 WHERE t.user_id=NEW.user_id AND NOT t.completed AND t.estimate_minutes IS NULL
 AND m.duration BETWEEN 1 AND 1440
 AND NOT EXISTS(SELECT FROM focus_sessions f WHERE f.user_id=t.user_id AND f.task_id=t.id AND f.mode<>'break')
 AND NOT EXISTS(SELECT FROM effort_forecasts e WHERE e.user_id=t.user_id AND e.task_id=t.id)
 ORDER BY t.due_date,t.id LIMIT 100 ON CONFLICT DO NOTHING;
 RETURN NEW;
END $$;
CREATE TRIGGER capture_effort AFTER UPDATE OF daily_at ON intelligence_jobs FOR EACH ROW
WHEN (NEW.last_success_at IS DISTINCT FROM OLD.last_success_at) EXECUTE FUNCTION record_effort();

CREATE FUNCTION forget_effort() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 DELETE FROM effort_forecasts WHERE user_id=NEW.user_id;
 RETURN NEW;
END $$;
CREATE TRIGGER forget_disabled AFTER INSERT OR UPDATE ON intelligence_prefs FOR EACH ROW
WHEN (NOT (NEW.enabled AND NEW.scheduling_enabled)) EXECUTE FUNCTION forget_effort();
CREATE TRIGGER forget_reset AFTER UPDATE ON planning_preferences FOR EACH ROW
WHEN (NOT NEW.adaptive OR NEW.reset_at IS DISTINCT FROM OLD.reset_at) EXECUTE FUNCTION forget_effort();
CREATE TRIGGER forget_initial AFTER INSERT ON planning_preferences FOR EACH ROW
WHEN (NOT NEW.adaptive OR NEW.reset_at IS NOT NULL) EXECUTE FUNCTION forget_effort();

CREATE FUNCTION forget_changed_effort() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 DELETE FROM effort_forecasts WHERE user_id=NEW.user_id AND task_id=NEW.id;
 RETURN NEW;
END $$;
CREATE TRIGGER changed_effort AFTER UPDATE ON tasks FOR EACH ROW
WHEN (NEW.title IS DISTINCT FROM OLD.title OR (OLD.completed AND NOT NEW.completed)
 OR NEW.estimate_minutes IS DISTINCT FROM OLD.estimate_minutes) EXECUTE FUNCTION forget_changed_effort();
