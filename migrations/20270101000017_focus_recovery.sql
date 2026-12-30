ALTER TABLE focus_sessions ADD COLUMN interruptions integer NOT NULL DEFAULT 0 CHECK(interruptions>=0),
    ADD COLUMN paused_ms bigint NOT NULL DEFAULT 0 CHECK(paused_ms>=0);
CREATE INDEX productive_focus ON focus_sessions(user_id,task_id,started_at) WHERE mode<>'break';
