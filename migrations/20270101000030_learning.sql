CREATE TABLE learning_records (
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 id uuid NOT NULL, kind text NOT NULL, title text NOT NULL,
 goal_id uuid REFERENCES goals ON DELETE SET NULL,
 project_id uuid REFERENCES projects ON DELETE SET NULL,
 revision integer NOT NULL DEFAULT 1,
 PRIMARY KEY(user_id,id)
);
CREATE TABLE learning_steps (
 user_id uuid NOT NULL, record_id uuid NOT NULL, revision integer NOT NULL,
 stage text NOT NULL, note text NOT NULL, recorded_on date NOT NULL,
 task_id uuid REFERENCES tasks ON DELETE SET NULL,
 event_id uuid REFERENCES calendar_events ON DELETE SET NULL,
 PRIMARY KEY(user_id,record_id,revision),
 FOREIGN KEY(user_id,record_id) REFERENCES learning_records ON DELETE CASCADE
);
