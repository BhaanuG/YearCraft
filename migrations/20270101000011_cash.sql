CREATE TABLE cash_accounts(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(), user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    name text NOT NULL CHECK(length(name) BETWEEN 1 AND 80), balance numeric(14,2) NOT NULL,
    reserve numeric(14,2) NOT NULL CHECK(reserve>=0), UNIQUE(user_id,name)
);
CREATE TABLE cash_rules(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(), user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    name text NOT NULL CHECK(length(name) BETWEEN 1 AND 80),
    kind text NOT NULL CHECK(kind IN ('income','expense','bill','subscription')),
    amount numeric(14,2) NOT NULL CHECK(amount>0), due date NOT NULL, monthly boolean NOT NULL,
    UNIQUE(user_id,name,kind)
);
CREATE TABLE savings_entries(
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    id uuid NOT NULL, account_id uuid NOT NULL REFERENCES cash_accounts ON DELETE CASCADE, goal_id uuid NOT NULL REFERENCES savings_goals ON DELETE CASCADE,
    amount numeric(14,2) NOT NULL CHECK(amount>0), recorded_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,id)
);
CREATE TRIGGER accounts_changed AFTER INSERT OR UPDATE OR DELETE ON cash_accounts FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence();
CREATE TRIGGER cash_changed AFTER INSERT OR UPDATE OR DELETE ON cash_rules FOR EACH ROW EXECUTE FUNCTION invalidate_intelligence();
