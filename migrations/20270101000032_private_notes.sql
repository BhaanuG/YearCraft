CREATE TABLE private_notes(
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,id uuid NOT NULL,
 title text NOT NULL,body text NOT NULL,collection text NOT NULL,
 pinned boolean NOT NULL,favorite boolean NOT NULL,archived boolean NOT NULL,
 revision bigint NOT NULL DEFAULT 1,updated_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(user_id,id)
);
CREATE INDEX recent_notes ON private_notes(user_id,archived,pinned DESC,updated_at DESC);
