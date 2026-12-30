CREATE TABLE planning_preferences(
 user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
 adaptive boolean NOT NULL DEFAULT true, reset_at timestamptz,
 alerts boolean NOT NULL DEFAULT true, push boolean NOT NULL DEFAULT false,
 quiet_start int NOT NULL DEFAULT 22 CHECK(quiet_start BETWEEN 0 AND 23),
 quiet_end int NOT NULL DEFAULT 7 CHECK(quiet_end BETWEEN 0 AND 23)
);
CREATE TABLE planning_notices(
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 topic text NOT NULL,insight_id uuid REFERENCES insights ON DELETE CASCADE,
 created_at timestamptz NOT NULL DEFAULT now(),read_at timestamptz,
 remind_at timestamptz NOT NULL DEFAULT now(),pushed_at timestamptz,
 UNIQUE(user_id,topic)
);
CREATE INDEX notice_due ON planning_notices(remind_at) WHERE read_at IS NULL AND pushed_at IS NULL;
CREATE INDEX notice_history ON planning_notices(user_id,created_at DESC);
CREATE FUNCTION planning_quiet(hr int,a int,b int) RETURNS boolean LANGUAGE sql IMMUTABLE AS $$
 SELECT CASE WHEN a>b THEN hr>=a OR hr<b ELSE hr>=a AND hr<b END
$$;
CREATE FUNCTION plan_notice() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF EXISTS(SELECT FROM planning_preferences WHERE user_id=NEW.user_id AND NOT alerts) THEN RETURN NULL; END IF;
 IF TG_TABLE_NAME='insights' THEN
  IF NEW.status IN ('new','active') AND (NEW.payload->>'urgency'<>'info' OR NEW.category='habit') THEN
   INSERT INTO planning_notices(user_id,topic,insight_id) VALUES(NEW.user_id,NEW.rec_key,NEW.id)
    ON CONFLICT(user_id,topic) DO UPDATE SET insight_id=excluded.insight_id;
  END IF;
 ELSE
  INSERT INTO planning_notices(user_id,topic) VALUES(NEW.user_id,'review:'||NEW.period||':'||NEW.starts_on) ON CONFLICT DO NOTHING;
 END IF;
 DELETE FROM planning_notices WHERE user_id=NEW.user_id AND created_at<now()-interval '90 days';
 RETURN NULL;
END $$;
CREATE TRIGGER insight_notices AFTER INSERT ON insights FOR EACH ROW EXECUTE FUNCTION plan_notice();
CREATE TRIGGER review_notices AFTER INSERT ON period_reviews FOR EACH ROW EXECUTE FUNCTION plan_notice();

ALTER TABLE period_reviews ADD COLUMN details jsonb NOT NULL DEFAULT '{}', ADD COLUMN reflection text NOT NULL DEFAULT '';
CREATE FUNCTION enrich_review() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
 pref intelligence_prefs%ROWTYPE;
 zone_name text;
 a timestamptz;
 b timestamptz;
BEGIN
 SELECT * INTO pref FROM intelligence_prefs WHERE user_id=NEW.user_id;
 SELECT coalesce(e.timezone,p.timezone,'UTC') INTO zone_name FROM user_preferences p LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=NEW.user_id;
 a:=NEW.starts_on::timestamp AT TIME ZONE zone_name;
 b:=NEW.ends_before::timestamp AT TIME ZONE zone_name;
 NEW.details:=jsonb_build_object(
 'Due in period and still open',(SELECT count(*) FROM tasks WHERE user_id=NEW.user_id AND NOT completed AND due_date>=NEW.starts_on AND due_date<NEW.ends_before),
 'High priority completions',(SELECT count(*) FROM tasks WHERE user_id=NEW.user_id AND completed_at>=a AND completed_at<b AND priority=2),
 'Projects with completed tasks',(SELECT count(DISTINCT project_id) FROM tasks WHERE user_id=NEW.user_id AND completed_at>=a AND completed_at<b),
 'Median absolute estimate error in minutes',(SELECT percentile_disc(0.5) WITHIN GROUP(ORDER BY abs(estimate_minutes-minutes)) FROM tasks t JOIN
 (SELECT task_id,sum(actual_minutes) minutes FROM focus_sessions WHERE user_id=NEW.user_id AND mode<>'break' AND ended_at<=b GROUP BY task_id) f ON f.task_id=t.id
 WHERE t.user_id=NEW.user_id AND completed_at>=a AND completed_at<b AND estimate_minutes IS NOT NULL HAVING count(*)>=3));
 IF coalesce(pref.goals_enabled,true) THEN
 NEW.details:=NEW.details||jsonb_build_object('Goals reached',(SELECT count(*) FROM goals WHERE user_id=NEW.user_id AND completed_at>=a AND completed_at<b)); END IF;
 IF coalesce(pref.finance_enabled,true) THEN
 NEW.details:=NEW.details||jsonb_build_object('Net recorded flow',(SELECT sum(CASE WHEN is_income THEN amount ELSE -amount END)::text FROM transactions WHERE user_id=NEW.user_id AND occurred_on>=NEW.starts_on AND occurred_on<NEW.ends_before)); END IF;
 IF coalesce(pref.habits_enabled,true) THEN
 NEW.details:=NEW.details||jsonb_build_object('Habit completions',(SELECT count(*) FROM habit_logs WHERE user_id=NEW.user_id AND completed AND logged_on>=NEW.starts_on AND logged_on<NEW.ends_before)); END IF;
 IF pref.wellness_enabled THEN
 NEW.details:=NEW.details||jsonb_build_object('Average sleep hours',(SELECT round(avg(sleep_hours),2)::text FROM health_logs WHERE user_id=NEW.user_id AND logged_on>=NEW.starts_on AND logged_on<NEW.ends_before HAVING count(sleep_hours)>=5)); END IF;
 NEW.details:=jsonb_strip_nulls(NEW.details);
 RETURN NEW;
END $$;
CREATE TRIGGER review_context BEFORE INSERT ON period_reviews FOR EACH ROW EXECUTE FUNCTION enrich_review();
CREATE FUNCTION clear_review_context() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT NEW.enabled OR NOT NEW.scheduling_enabled THEN
 DELETE FROM planning_notices WHERE user_id=NEW.user_id AND insight_id IS NULL;
 ELSE
 UPDATE period_reviews SET details=details - array_remove(ARRAY[
 CASE WHEN NOT NEW.goals_enabled THEN 'Goals reached' END,
 CASE WHEN NOT NEW.finance_enabled THEN 'Net recorded flow' END,
 CASE WHEN NOT NEW.habits_enabled THEN 'Habit completions' END,
 CASE WHEN NOT NEW.wellness_enabled THEN 'Average sleep hours' END],NULL)
 WHERE user_id=NEW.user_id;
 END IF;
 RETURN NULL;
END $$;
CREATE TRIGGER clear_review_context AFTER INSERT OR UPDATE ON intelligence_prefs FOR EACH ROW EXECUTE FUNCTION clear_review_context();
CREATE FUNCTION refresh_personalization() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='UPDATE' AND NEW.reset_at IS NOT DISTINCT FROM OLD.reset_at AND NEW.adaptive=OLD.adaptive THEN RETURN NULL; END IF;
 DELETE FROM insights WHERE user_id=NEW.user_id AND rec_key LIKE 'focus:window:%';
 RETURN NEW;
END $$;
CREATE TRIGGER reset_patterns AFTER INSERT OR UPDATE OF adaptive,reset_at ON planning_preferences FOR EACH ROW EXECUTE FUNCTION refresh_personalization();
CREATE TRIGGER invalidate_patterns AFTER INSERT OR UPDATE ON planning_preferences FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence();
CREATE FUNCTION comparable_minutes(owner_id uuid) RETURNS TABLE(label text,duration bigint) LANGUAGE sql STABLE AS $$
 WITH totals AS (
 SELECT t.id,lower(trim(t.title)) task_name,sum(f.actual_minutes) minutes
 FROM tasks t JOIN focus_sessions f ON f.user_id=owner_id AND f.task_id=t.id
 LEFT JOIN planning_preferences a ON a.user_id=owner_id
 WHERE t.user_id=owner_id AND t.completed AND t.completed_at>=now()-interval '180 days'
 AND f.started_at>greatest(now()-interval '180 days',a.reset_at)
 AND coalesce(a.adaptive,true) AND f.mode<>'break' AND f.actual_minutes>0 AND f.ended_at BETWEEN f.started_at AND now()
 AND NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=owner_id AND NOT(enabled AND scheduling_enabled))
 GROUP BY t.id)
 SELECT task_name,percentile_disc(0.5) WITHIN GROUP(ORDER BY minutes) FROM totals GROUP BY task_name HAVING count(*)>=3
$$;
