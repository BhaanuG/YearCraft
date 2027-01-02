ALTER TABLE projects ADD COLUMN description text NOT NULL DEFAULT '' CHECK(length(description)<=2000),
 ADD COLUMN deadline date;
ALTER TABLE tasks ADD COLUMN project_milestone boolean NOT NULL DEFAULT false,
 ADD CONSTRAINT milestone_needs_project CHECK(NOT project_milestone OR project_id IS NOT NULL);

CREATE FUNCTION clear_project_marker() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NEW.project_id IS NULL THEN NEW.project_milestone:=false; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER clear_project_marker BEFORE UPDATE OF project_id ON tasks
 FOR EACH ROW EXECUTE FUNCTION clear_project_marker();
