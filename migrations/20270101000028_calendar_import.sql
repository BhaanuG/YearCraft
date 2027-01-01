ALTER TABLE calendar_events ADD COLUMN import_uid text;
CREATE UNIQUE INDEX calendar_import_once ON calendar_events(user_id,import_uid) WHERE import_uid IS NOT NULL;
