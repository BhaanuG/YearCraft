ALTER TABLE tasks ADD COLUMN goal_id uuid REFERENCES goals(id) ON DELETE SET NULL;
CREATE INDEX goal_work ON tasks(user_id,goal_id) WHERE goal_id IS NOT NULL;
ALTER TABLE goals ADD COLUMN habit_id uuid REFERENCES habits(id) ON DELETE SET NULL,
    ADD COLUMN savings_id uuid REFERENCES savings_goals(id) ON DELETE SET NULL,
    ADD COLUMN project text CHECK(length(project) BETWEEN 1 AND 80);

-- Include linked goal evidence in the same leased publication.
CREATE FUNCTION include_linked_goals() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.dirty && ARRAY['scheduling','habit','finance'] AND NOT ('goal'=ANY(NEW.dirty))
       AND EXISTS(SELECT FROM goals WHERE user_id=NEW.user_id) THEN
        NEW.dirty:=array_append(NEW.dirty,'goal');
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER include_linked BEFORE UPDATE OF dirty ON intelligence_jobs
    FOR EACH ROW EXECUTE FUNCTION include_linked_goals();

ALTER TABLE period_reviews ADD COLUMN milestones bigint;
CREATE FUNCTION review_milestones() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE zone text;
BEGIN
    IF NOT EXISTS(SELECT FROM intelligence_prefs WHERE user_id=NEW.user_id AND NOT (enabled AND goals_enabled)) THEN
        SELECT coalesce(e.timezone,p.timezone) INTO zone FROM user_preferences p
            LEFT JOIN user_environment_prefs e USING(user_id) WHERE p.user_id=NEW.user_id;
        SELECT count(*) INTO NEW.milestones FROM goal_milestones WHERE user_id=NEW.user_id AND completed
            AND completed_at>= (NEW.starts_on::timestamp AT TIME ZONE zone)
            AND completed_at< (NEW.ends_before::timestamp AT TIME ZONE zone);
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER review_milestones BEFORE INSERT ON period_reviews FOR EACH ROW EXECUTE FUNCTION review_milestones();
CREATE FUNCTION clear_linked() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT (NEW.enabled AND NEW.goals_enabled) THEN
        UPDATE period_reviews SET milestones=NULL WHERE user_id=NEW.user_id;
    END IF;
    IF NOT (NEW.enabled AND NEW.goals_enabled AND NEW.scheduling_enabled AND NEW.finance_enabled AND NEW.habits_enabled) THEN
        DELETE FROM insights WHERE user_id=NEW.user_id AND rec_key LIKE 'linked:%';
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER clear_linked AFTER INSERT OR UPDATE ON intelligence_prefs FOR EACH ROW EXECUTE FUNCTION clear_linked();
