-- Only the disposable CI database. Never modify existing records.
DO $$
DECLARE t text; found_row boolean;
BEGIN
  IF NOT EXISTS (SELECT FROM users WHERE email LIKE 'vault-%@example.test') THEN
    RAISE EXCEPTION 'Missing auth-only browser fixture';
  END IF;
  FOR t IN SELECT table_name FROM information_schema.columns
    WHERE table_schema='public' AND column_name='user_id' AND table_name <> 'sessions'
  LOOP
    EXECUTE format('SELECT EXISTS (SELECT FROM public.%I r JOIN users u ON r.user_id=u.id WHERE u.email LIKE $1)', t)
      INTO found_row USING 'vault-%@example.test';
    IF found_row THEN RAISE EXCEPTION 'Unexpected auth-only record in %', t; END IF;
  END LOOP;
END $$;
