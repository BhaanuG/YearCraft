-- Deadline previews repeat task titles and have no action ledger of their own.
CREATE FUNCTION forget_task_notice() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 DELETE FROM insights WHERE user_id=OLD.user_id AND category='scheduling'
   AND rec_key LIKE 'due:'||OLD.id::text||':%' AND operation IS NULL;
 RETURN NULL;
END $$;
CREATE TRIGGER forget_task_notice AFTER DELETE ON tasks
 FOR EACH ROW EXECUTE FUNCTION forget_task_notice();

DELETE FROM insights i WHERE i.category='scheduling' AND i.rec_key LIKE 'due:%'
 AND i.operation IS NULL AND NOT EXISTS(
    SELECT FROM tasks t WHERE t.user_id=i.user_id AND t.id::text=split_part(i.rec_key,':',2)
 );
