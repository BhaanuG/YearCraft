-- Cross-device persistence for user-defined custom daily targets (Targets & Schedule).
CREATE TABLE IF NOT EXISTS user_custom_targets (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    items_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
