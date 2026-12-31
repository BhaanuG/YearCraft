ALTER TABLE private_notes
 ADD COLUMN project_id uuid REFERENCES projects ON DELETE SET NULL,
 ADD COLUMN goal_id uuid REFERENCES goals ON DELETE SET NULL;
CREATE INDEX private_notes_page ON private_notes(user_id,pinned DESC,updated_at DESC,id DESC);
CREATE TABLE private_note_history(
 user_id uuid NOT NULL,note_id uuid NOT NULL,revision bigint NOT NULL,previous jsonb NOT NULL,
 PRIMARY KEY(user_id,note_id,revision),
 FOREIGN KEY(user_id,note_id) REFERENCES private_notes ON DELETE CASCADE
);
CREATE FUNCTION retain_note_history() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NEW.revision=OLD.revision THEN
    NEW.revision=OLD.revision+1;
    NEW.updated_at=now();
 END IF;
 INSERT INTO private_note_history VALUES(OLD.user_id,OLD.id,OLD.revision,to_jsonb(OLD)-'user_id');
 DELETE FROM private_note_history WHERE user_id=OLD.user_id AND note_id=OLD.id AND revision<=OLD.revision-10;
 RETURN NEW;
END $$;
CREATE TRIGGER note_history BEFORE UPDATE ON private_notes FOR EACH ROW EXECUTE FUNCTION retain_note_history();
