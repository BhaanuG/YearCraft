ALTER TABLE tasks
 ADD COLUMN recurrence text CHECK(recurrence IN ('daily','weekly','month_end')),
 ADD COLUMN follows_task uuid,
 ADD CONSTRAINT unique_successor UNIQUE(user_id,follows_task);

-- A completed occurrence stays in history. Reopening it must not erase or duplicate its successor.
CREATE FUNCTION advance_task_series() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 INSERT INTO tasks(user_id,title,notes,priority,due_date,estimate_minutes,goal_id,project_id,recurrence,follows_task)
 VALUES(NEW.user_id,NEW.title,NEW.notes,NEW.priority,
 CASE NEW.recurrence
 WHEN 'daily' THEN NEW.due_date+1
 WHEN 'weekly' THEN NEW.due_date+7
 WHEN 'month_end' THEN (date_trunc('month',NEW.due_date::timestamp)+interval '2 months - 1 day')::date
 END,NEW.estimate_minutes,NEW.goal_id,NEW.project_id,NEW.recurrence,NEW.id)
 ON CONFLICT(user_id,follows_task) DO NOTHING;
 RETURN NEW;
END $$;
CREATE TRIGGER advance_task_series AFTER UPDATE OF completed ON tasks FOR EACH ROW
 WHEN (NEW.completed AND NOT OLD.completed AND NEW.recurrence IS NOT NULL AND NEW.due_date IS NOT NULL)
 EXECUTE FUNCTION advance_task_series();
