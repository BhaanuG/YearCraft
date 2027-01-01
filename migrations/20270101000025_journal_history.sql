CREATE TABLE journal_versions (
  user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
  id uuid NOT NULL REFERENCES journal_entries ON DELETE CASCADE,
  entry_date date NOT NULL,
  title text NOT NULL,
  content text NOT NULL,
  updated_at timestamptz NOT NULL,
  PRIMARY KEY(user_id,entry_date,updated_at)
);
CREATE FUNCTION remember_journal() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 INSERT INTO journal_versions(user_id,id,entry_date,title,content,updated_at)
 VALUES(OLD.user_id,OLD.id,OLD.entry_date,OLD.title,OLD.content,OLD.updated_at);
 DELETE FROM journal_versions WHERE user_id=OLD.user_id AND entry_date=OLD.entry_date AND updated_at IN (
    SELECT updated_at FROM journal_versions WHERE user_id=OLD.user_id AND entry_date=OLD.entry_date
    ORDER BY updated_at DESC OFFSET 10
 );
 RETURN NEW;
END $$;
CREATE TRIGGER remember_entry AFTER UPDATE OF content,title ON journal_entries
 FOR EACH ROW WHEN (OLD.title IS DISTINCT FROM NEW.title OR OLD.content IS DISTINCT FROM NEW.content)
 EXECUTE FUNCTION remember_journal();
