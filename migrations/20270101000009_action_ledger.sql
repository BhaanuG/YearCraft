-- Keep the execution on its originating version. Consent and retention already
-- delete these rows, independently of the user's actual tasks and plans.
ALTER TABLE insights
    ADD COLUMN operation text CHECK(operation IN ('task','event','milestone','routine','deadline')),
    ADD COLUMN result_id uuid,
    ADD COLUMN result_snapshot jsonb,
    ADD COLUMN previous_value text,
    ADD COLUMN undone_at timestamptz,
    ADD COLUMN viewed_at timestamptz,
    ADD COLUMN decided_at timestamptz;
CREATE INDEX insight_actions ON insights(user_id,executed_at DESC) WHERE operation IS NOT NULL;

-- Carry dismissals through a temporary disappearance. The recommendation key
-- changes when the underlying plan or the affected set changes.
CREATE FUNCTION retain_insight_choice() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.status='new' THEN
        SELECT status,snooze_until INTO NEW.status,NEW.snooze_until FROM insights
        WHERE user_id=NEW.user_id AND rec_key=NEW.rec_key AND decided_at IS NOT NULL
          AND generated_at>now()-interval '90 days'
        ORDER BY decided_at DESC LIMIT 1;
        IF NEW.status IS NULL OR NEW.status NOT IN ('dismissed','snoozed')
            OR (NEW.status='snoozed' AND NEW.snooze_until<=now()) THEN
            NEW.status:='new';
            NEW.snooze_until:=NULL;
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER retain_choice BEFORE INSERT ON insights
    FOR EACH ROW EXECUTE FUNCTION retain_insight_choice();

CREATE FUNCTION erase_legacy_feedback() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM recommendation_feedback WHERE user_id=coalesce(NEW.user_id,OLD.user_id)
      AND NOT coalesce(NEW.enabled AND CASE split_part(rec_key,':',1)
        WHEN 'goal' THEN NEW.goals_enabled WHEN 'fin' THEN NEW.finance_enabled
        WHEN 'habit' THEN NEW.habits_enabled WHEN 'wellness' THEN NEW.wellness_enabled
        WHEN 'sched' THEN NEW.scheduling_enabled ELSE false END,false);
    RETURN NULL;
END $$;
CREATE TRIGGER erase_feedback AFTER INSERT OR UPDATE OR DELETE ON intelligence_prefs
    FOR EACH ROW EXECUTE FUNCTION erase_legacy_feedback();

UPDATE intelligence_jobs SET dirty=ARRAY['all'],lease=NULL,due_at=now(),retry_at=now();

CREATE FUNCTION undo_insight(owner_id uuid, version_id uuid) RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE
    action insights%ROWTYPE;
BEGIN
    SELECT * INTO action FROM insights WHERE user_id=owner_id AND id=version_id
        AND operation IS NOT NULL FOR UPDATE;
    IF NOT FOUND THEN RETURN false; END IF;
    IF action.undone_at IS NOT NULL THEN RETURN true; END IF;
    IF action.executed_at < now()-interval '7 days' THEN RETURN false; END IF;

    CASE action.operation
        WHEN 'task' THEN
            DELETE FROM tasks t WHERE user_id=owner_id AND id=action.result_id
                AND to_jsonb(t)=action.result_snapshot
                AND NOT EXISTS(SELECT FROM focus_sessions WHERE user_id=owner_id AND task_id=t.id);
        WHEN 'milestone' THEN
            DELETE FROM goal_milestones m WHERE user_id=owner_id AND id=action.result_id
                AND to_jsonb(m)=action.result_snapshot;
        WHEN 'event' THEN
            DELETE FROM calendar_events e WHERE user_id=owner_id AND id=action.result_id
                AND to_jsonb(e)=action.result_snapshot;
        WHEN 'routine' THEN
            UPDATE habits h SET target_per_week=action.previous_value::smallint
            WHERE user_id=owner_id AND id=action.result_id AND to_jsonb(h)=action.result_snapshot;
        WHEN 'deadline' THEN
            UPDATE savings_goals g SET target_date=action.previous_value::date,updated_at=now()
            WHERE user_id=owner_id AND id=action.result_id AND to_jsonb(g)=action.result_snapshot;
    END CASE;
    IF NOT FOUND THEN RETURN false; END IF;
    UPDATE insights SET undone_at=now(),status='resolved',current_version=false
        WHERE user_id=owner_id AND id=version_id;
    UPDATE insights SET current_version=false,status='superseded'
        WHERE user_id=owner_id AND rec_key=action.rec_key AND current_version
          AND executed_at IS NULL AND status IN ('accepted','modified');
    UPDATE intelligence_jobs SET dirty=ARRAY['all'],due_at=now(),retry_at=now(),lease=NULL WHERE user_id=owner_id;
    RETURN true;
END $$;
