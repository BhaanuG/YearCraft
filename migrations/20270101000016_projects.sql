CREATE TABLE projects (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    name text NOT NULL CHECK(length(name) BETWEEN 1 AND 80),
    archived boolean NOT NULL DEFAULT false,
    revision bigint NOT NULL DEFAULT 1,
    UNIQUE(user_id,name)
);
INSERT INTO projects(user_id,name) SELECT DISTINCT user_id,project FROM goals WHERE project IS NOT NULL;
ALTER TABLE goals ADD CONSTRAINT goal_project FOREIGN KEY(user_id,project)
    REFERENCES projects(user_id,name) ON UPDATE CASCADE;
ALTER TABLE tasks ADD COLUMN project_id uuid REFERENCES projects ON DELETE SET NULL;
CREATE INDEX tasks_by_project ON tasks(user_id,project_id) WHERE project_id IS NOT NULL;
CREATE TRIGGER project_refresh AFTER INSERT OR UPDATE OR DELETE ON projects
    FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence();
