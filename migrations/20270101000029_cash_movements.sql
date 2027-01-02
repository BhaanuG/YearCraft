CREATE TABLE debts (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 name text NOT NULL CHECK(length(name) BETWEEN 1 AND 80),
 outstanding numeric(14,2) NOT NULL CHECK(outstanding>=0),
 UNIQUE(user_id,name)
);
CREATE TABLE cash_movements (
 user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
 id uuid NOT NULL,
 source uuid NOT NULL REFERENCES cash_accounts ON DELETE CASCADE,
 destination uuid REFERENCES cash_accounts ON DELETE CASCADE,
 debt uuid REFERENCES debts ON DELETE CASCADE,
 amount numeric(14,2) NOT NULL CHECK(amount>0),
 recorded_at timestamptz NOT NULL DEFAULT now(),
 CHECK(num_nonnulls(destination,debt)=1 AND source IS DISTINCT FROM destination),
 PRIMARY KEY(user_id,id)
);
CREATE INDEX recent_movements ON cash_movements(user_id,recorded_at DESC);
