# YearCraft — Database Design

## 1. Core Principles
- **Normalized PostgreSQL Schema** with UUID primary keys (`gen_random_uuid()`).
- **Strict User Isolation:** Every user-owned table has `user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`.
- **Financial Precision:** `NUMERIC(14, 2)` mapped to `rust_decimal::Decimal`.
- **Timestamps:** `TIMESTAMPTZ NOT NULL DEFAULT NOW()`.

## 2. Core tables
- `users`, `sessions`, `user_preferences`
- `tasks`, `habits`, `habit_logs`, `daily_moods`, `journal_entries`
- `calendar_events`
- `health_logs` (water, sleep, steps), `workouts`, `meals`
- `goals`, `goal_milestones`
- `transactions`, `budgets`, `savings_goals`
- `content_items`
- `vision_board_items`
- `monthly_resets`

## 3. Intelligence records

- `intelligence_prefs` controls global and category analysis. Wellness starts off.
- `intelligence_jobs` coalesces writes by account and category. Its previous JSON snapshot column is unused.
- `insights` has one current version per owner and stable recommendation key. Payloads include source IDs, evidence and assumptions. Decisions, action results and undo timestamps stay on their originating version. The old `recommendation_feedback` table preserves prior choices.
- `period_reviews` stores the last closed period of each length on rollover. The primary key prevents duplicate snapshots during retry.
- Migrations 006 through 009 are applied in order. Run the migration owner separately from the runtime role where applicable. The application role needs table access and permission to use generated identities.
