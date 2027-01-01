ALTER TABLE tasks ADD COLUMN course_id uuid,
 ADD CONSTRAINT task_course FOREIGN KEY(user_id,course_id)
 REFERENCES learning_records(user_id,id) ON DELETE SET NULL (course_id);
CREATE INDEX course_topics ON tasks(user_id,course_id) WHERE course_id IS NOT NULL;
