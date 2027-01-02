ALTER TABLE intelligence_jobs ADD COLUMN last_success_at timestamptz;

-- publish_insights clears the valid lease and advances daily_at in one transaction.
-- Retry, invalidation and failed publication must not advance this checkpoint.
CREATE FUNCTION checkpoint_publication() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.last_success_at := clock_timestamp();
    RETURN NEW;
END $$;
CREATE TRIGGER publication_checkpoint BEFORE UPDATE OF daily_at ON intelligence_jobs
FOR EACH ROW WHEN (OLD.lease IS NOT NULL AND NEW.lease IS NULL
    AND cardinality(NEW.dirty)=0 AND NEW.failures=0 AND NEW.daily_at>now())
EXECUTE FUNCTION checkpoint_publication();
