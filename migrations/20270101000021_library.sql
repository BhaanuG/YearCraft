ALTER TABLE user_environment_prefs ADD COLUMN palette text NOT NULL DEFAULT 'natural' CHECK(palette IN ('natural','grove','glacier','clay'));
CREATE TABLE reading_books(
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 id uuid NOT NULL,title text NOT NULL CHECK(length(title) BETWEEN 1 AND 180),
 author text NOT NULL CHECK(length(author)<=120),
 pages int NOT NULL CHECK(pages BETWEEN 1 AND 100000),page int NOT NULL CHECK(page BETWEEN 0 AND pages),
 revision bigint NOT NULL DEFAULT 1, updated_at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY(user_id,id)
);
CREATE TABLE balance_weeks(
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 week date NOT NULL,ratings int[] NOT NULL CHECK(cardinality(ratings)=8 AND 0<=ALL(ratings) AND 10>=ALL(ratings)),
 intention text NOT NULL CHECK(length(intention)<=400), revision bigint NOT NULL DEFAULT 1, PRIMARY KEY(user_id,week)
);