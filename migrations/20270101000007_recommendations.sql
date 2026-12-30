ALTER TABLE intelligence_jobs
    ADD COLUMN failures int NOT NULL DEFAULT 0,
    ADD COLUMN dirty text[] NOT NULL DEFAULT ARRAY['all'],
    ADD COLUMN daily_at timestamptz NOT NULL DEFAULT now();
UPDATE intelligence_jobs SET due_at=now(), retry_at=now(), lease=NULL, recommendations=NULL;

CREATE TABLE insights (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    rec_key text NOT NULL,
    version bigint GENERATED ALWAYS AS IDENTITY,
    category text NOT NULL,
    payload jsonb NOT NULL,
    generated_at timestamptz NOT NULL DEFAULT now(),
    valid_until timestamptz NOT NULL,
    current_version boolean NOT NULL DEFAULT true,
    status text NOT NULL DEFAULT 'new' CHECK(status IN
        ('new','active','viewed','accepted','modified','dismissed','snoozed','resolved','expired','superseded')),
    snooze_until timestamptz,
    executed_at timestamptz,
    task_id uuid REFERENCES tasks ON DELETE SET NULL
);
CREATE UNIQUE INDEX insight_current ON insights(user_id,rec_key) WHERE current_version;
CREATE INDEX insight_history ON insights(user_id,generated_at DESC);

CREATE OR REPLACE FUNCTION invalidate_intelligence() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    owner_id uuid := coalesce(NEW.user_id, OLD.user_id);
    area text := CASE
        WHEN TG_TABLE_NAME IN ('tasks','focus_sessions','calendar_events') THEN 'scheduling'
        WHEN TG_TABLE_NAME IN ('goals','goal_milestones') THEN 'goal'
        WHEN TG_TABLE_NAME IN ('habits','habit_logs') THEN 'habit'
        WHEN TG_TABLE_NAME IN ('health_logs','daily_moods','workouts') THEN 'wellness'
        WHEN TG_TABLE_NAME IN ('transactions','savings_goals','budgets') THEN 'finance'
        ELSE 'all' END;
BEGIN
    IF NOT EXISTS (SELECT FROM users WHERE id=owner_id) THEN RETURN NULL; END IF;
    INSERT INTO intelligence_jobs(user_id) VALUES(owner_id)
    ON CONFLICT(user_id) DO UPDATE SET due_at=now(), retry_at=now(), lease=NULL,
        failures=0, recommendations=NULL,
        dirty=CASE WHEN area=ANY(intelligence_jobs.dirty) THEN intelligence_jobs.dirty
                   ELSE array_append(intelligence_jobs.dirty,area) END;
    IF TG_TABLE_NAME='intelligence_prefs' THEN
        DELETE FROM insights WHERE user_id=owner_id AND NOT coalesce(NEW.enabled AND
            CASE category WHEN 'goal' THEN NEW.goals_enabled WHEN 'finance' THEN NEW.finance_enabled
            WHEN 'scheduling' THEN NEW.scheduling_enabled WHEN 'habit' THEN NEW.habits_enabled
            WHEN 'wellness' THEN NEW.wellness_enabled ELSE false END,false);
    END IF;
    RETURN NULL;
END $$;

-- Called under the job row lock. A daily refresh can replace evidence without
-- re-opening dismissed or executed actions for the same underlying issue.
CREATE FUNCTION publish_insights(owner_id uuid, token uuid, areas text[], items jsonb,
    tomorrow timestamptz) RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE
    item jsonb;
    prior insights%ROWTYPE;
    decision text;
BEGIN
    UPDATE intelligence_jobs SET dirty='{}',daily_at=tomorrow,due_at=tomorrow,
        retry_at=now(),lease=NULL,failures=0
    WHERE user_id=owner_id AND lease=token AND retry_at>clock_timestamp() AND tomorrow>clock_timestamp();
    IF NOT FOUND THEN RETURN false; END IF;

    UPDATE insights SET current_version=false,
        status=CASE WHEN executed_at IS NOT NULL OR status='dismissed' THEN status
                    WHEN valid_until<=now() THEN 'expired' ELSE 'resolved' END
    WHERE user_id=owner_id AND current_version AND ('all'=ANY(areas) OR category=ANY(areas))
        AND NOT EXISTS (SELECT FROM jsonb_array_elements(items) i WHERE i->>'key'=rec_key);

    FOR item IN SELECT * FROM jsonb_array_elements(items) LOOP
        SELECT * INTO prior FROM insights WHERE user_id=owner_id AND current_version AND rec_key=item->>'key';
        IF FOUND AND prior.payload=item THEN
            UPDATE insights SET valid_until=tomorrow,
                status=CASE WHEN status='new' OR (status='snoozed' AND snooze_until<=now()) THEN 'active' ELSE status END
            WHERE user_id=owner_id AND id=prior.id;
            CONTINUE;
        END IF;
        IF prior.id IS NOT NULL THEN
            UPDATE insights SET current_version=false,
                status=CASE WHEN status IN ('new','active','viewed') THEN 'superseded' ELSE status END
            WHERE user_id=owner_id AND id=prior.id;
            decision:=CASE WHEN prior.status IN ('accepted','modified','dismissed','snoozed') THEN prior.status ELSE 'new' END;
        ELSE
            SELECT status INTO decision FROM recommendation_feedback WHERE user_id=owner_id
                AND rec_key=item->>'key' AND status IN ('accepted','dismissed');
        END IF;
        INSERT INTO insights(user_id,rec_key,category,payload,valid_until,status,snooze_until)
            VALUES(owner_id,item->>'key',item->>'category',item,tomorrow,coalesce(decision,'new'),prior.snooze_until);
    END LOOP;
    DELETE FROM insights WHERE user_id=owner_id AND NOT current_version AND generated_at<now()-interval '90 days';
    RETURN true;
END $$;
