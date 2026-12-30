ALTER TABLE tasks
 ADD COLUMN study_stage smallint CHECK(study_stage BETWEEN 0 AND 5),
 ADD COLUMN study_until date,
 ADD COLUMN study_closed boolean NOT NULL DEFAULT false,
 ADD COLUMN recall text CHECK(recall IN ('again','hard','remembered')),
 ADD CONSTRAINT separate_study_repeats CHECK(study_stage IS NULL OR recurrence IS NULL);
CREATE INDEX study_queue ON tasks(user_id,due_date) WHERE study_stage IS NOT NULL AND NOT study_closed;
