ALTER TABLE habit_logs ADD COLUMN skipped boolean NOT NULL DEFAULT false,
 ADD CONSTRAINT skip_or_complete CHECK(NOT (skipped AND completed));
ALTER TABLE habits ADD COLUMN routine text NOT NULL DEFAULT '' CHECK(length(routine)<=60),
 ADD COLUMN weekdays text NOT NULL DEFAULT '1234567' CHECK(weekdays ~ '^[1-7]{1,7}$');
