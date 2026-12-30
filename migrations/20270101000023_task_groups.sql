ALTER TABLE tasks ADD COLUMN parent_id uuid REFERENCES tasks ON DELETE SET NULL,
 ADD COLUMN category text NOT NULL DEFAULT '' CHECK(length(category)<=60),
 ADD COLUMN tags text[] NOT NULL DEFAULT '{}' CHECK(cardinality(tags)<=12),
 ADD CONSTRAINT no_self_parent CHECK(parent_id<>id);
CREATE INDEX task_children ON tasks(user_id,parent_id) WHERE parent_id IS NOT NULL;

CREATE OR REPLACE FUNCTION advance_task_series() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 INSERT INTO tasks(user_id,title,notes,priority,due_date,estimate_minutes,goal_id,project_id,recurrence,follows_task,parent_id,category,tags)
 VALUES(NEW.user_id,NEW.title,NEW.notes,NEW.priority,
 CASE NEW.recurrence
 WHEN 'daily' THEN NEW.due_date+1
 WHEN 'weekly' THEN NEW.due_date+7
 WHEN 'month_end' THEN (date_trunc('month',NEW.due_date::timestamp)+interval '2 months - 1 day')::date
 END,NEW.estimate_minutes,NEW.goal_id,NEW.project_id,NEW.recurrence,NEW.id,NEW.parent_id,NEW.category,NEW.tags)
 ON CONFLICT(user_id,follows_task) DO NOTHING;
 RETURN NEW;
END $$;

CREATE TABLE task_templates(
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 id uuid NOT NULL DEFAULT gen_random_uuid(),
 title text NOT NULL, notes text, priority smallint NOT NULL,
 category text NOT NULL,tags text[] NOT NULL,estimate_minutes int,
 PRIMARY KEY(user_id,id),UNIQUE(user_id,title)
);