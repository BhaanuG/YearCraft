-- Persistent, consent-aware prediction and outcome tracking across intelligence categories.
-- Supports automatic maturation evaluation, exact Decimal error measurement, and duplicate prevention.

CREATE TABLE intelligence_predictions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    category text NOT NULL CHECK (category IN ('cash_flow', 'savings', 'task_effort', 'goal_completion', 'study')),
    subject_key text NOT NULL,
    model_version text NOT NULL,
    issued_at timestamptz NOT NULL DEFAULT now(),
    horizon_date date NOT NULL,
    predicted_value numeric(18, 2) NOT NULL,
    lower_bound numeric(18, 2),
    upper_bound numeric(18, 2),
    evidence_quality text NOT NULL CHECK (evidence_quality IN ('insufficient_data', 'limited_evidence', 'established_pattern')),
    assumptions text NOT NULL DEFAULT '',
    actual_value numeric(18, 2),
    signed_error numeric(18, 2),
    evaluated_at timestamptz,
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'evaluated', 'expired')),
    CHECK (lower_bound IS NULL OR upper_bound IS NULL OR lower_bound <= upper_bound),
    UNIQUE (user_id, category, subject_key, horizon_date)
);

CREATE INDEX idx_intel_predictions_user_status
    ON intelligence_predictions (user_id, status, horizon_date);

CREATE OR REPLACE FUNCTION forget_disabled_predictions() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT NEW.enabled THEN
        DELETE FROM intelligence_predictions WHERE user_id = NEW.user_id;
    ELSE
        IF NOT NEW.finance_enabled THEN
            DELETE FROM intelligence_predictions WHERE user_id = NEW.user_id AND category IN ('cash_flow', 'savings');
        END IF;
        IF NOT NEW.scheduling_enabled THEN
            DELETE FROM intelligence_predictions WHERE user_id = NEW.user_id AND category IN ('task_effort', 'study');
        END IF;
        IF NOT NEW.goals_enabled THEN
            DELETE FROM intelligence_predictions WHERE user_id = NEW.user_id AND category = 'goal_completion';
        END IF;
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_forget_disabled_predictions
    AFTER INSERT OR UPDATE ON intelligence_prefs
    FOR EACH ROW EXECUTE FUNCTION forget_disabled_predictions();

CREATE OR REPLACE FUNCTION forget_reset_predictions() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM intelligence_predictions WHERE user_id = NEW.user_id;
    RETURN NEW;
END $$;

CREATE TRIGGER trg_forget_reset_predictions
    AFTER UPDATE ON planning_preferences
    FOR EACH ROW
    WHEN (NOT NEW.adaptive OR NEW.reset_at IS DISTINCT FROM OLD.reset_at)
    EXECUTE FUNCTION forget_reset_predictions();
