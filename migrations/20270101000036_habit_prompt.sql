ALTER TABLE habits ADD COLUMN prompt_at time CHECK (prompt_at < time '24:00' AND extract(second from prompt_at) = 0);
